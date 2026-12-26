//! A PDF plan set in the app (the sheet view MarkupCraft and TakeoffCraft are built on): pages listed by their labels,
//! the page rendered by hayro (cc-io-takeoff `render_rgba`, the renderer auto count reads) into one texture, pan and
//! zoom about the pointer. The texture is re-rendered when the zoom moves to another half-octave step, capped at
//! `MAX_SIDE` pixels a side; between renders the last one is drawn scaled.

use cc_io_takeoff::pdfread::{self, Doc, PageInfo};
use egui::{Color32, Pos2, Rect, Sense, Vec2};
use serde_json::{Value, json};

use cc_markup::i18n::t0;

use crate::theme::Tokens;

/// The largest side of a page texture (GPU limits allow more; memory and render time say this).
const MAX_SIDE: f64 = 8192.0;
/// Zoom limits (screen pixels per PDF point).
const ZOOM_MIN: f64 = 0.02;
const ZOOM_MAX: f64 = 64.0;

/// One PDF of the project: what MarkupCraft's openPdf and the renderer read from it.
pub struct PdfFile {
    /// MarkupCraft's file id ("f1", "f2", …): its sheets are "<id>:<page index>"
    pub id: String,
    pub name: String,
    pub(crate) doc: Doc,
    pub pages: Vec<PageInfo>,
    /// the file as opened (Save writes a marked-up copy of it)
    pub(crate) bytes: std::sync::Arc<Vec<u8>>,
    /// each page's key ("f1:<index>") markups name their sheet by
    pub(crate) page_keys: Vec<String>,
    /// pages whose annotations MarkupCraft draws itself (annotMode "disable"): rendered without them while markups show
    pub(crate) annots_drawn: Vec<bool>,
    /// each page's view box and rotation as MarkupCraft read them (badge size, the text frame of new markups)
    pub(crate) page_views: Vec<([f64; 4], f64)>,
    /// annotations of the file that MarkupCraft rewrites on save (`f.removeRefs`)
    pub(crate) remove_refs: indexmap::IndexSet<String>,
    /// each page as MarkupCraft read it (its label and title block: the sheet's number and title, `sheetInfo`)
    pub(crate) recs: Vec<cc_io_markup::read::PageRec>,
    /// a blank set's paper and grid (blank.js), so an added blank page matches
    pub(crate) blank: Option<serde_json::Value>,
    /// the file's bookmarks (its outline, as read; edited in the Bookmarks panel) and whether they were edited (then
    /// Save writes them)
    pub bookmarks: Vec<cc_io_markup::read::Bookmark>,
    pub bookmarks_edited: bool,
    /// the file's `/MarkupCraftShell` extras (read from the Info entry; preserved on save)
    pub shell: Option<serde_json::Value>,
    /// a DWG / DXF opened as sheets: the drawing's set (the CAD count / geometry / layer tools read its `cad`), with
    /// `hash` set to the vector PDF's hash so marks planned from the set key the same sheets as the takeoff
    pub cad: Option<serde_json::Value>,
    /// the working copy with every sheet's page-content edits (`base-edit.js` `buildWorking`), when there are any:
    /// the view renders it and Save writes markups into it (`base-ui.js` `bytesFor`)
    pub(crate) base_work: Option<Vec<u8>>,
    /// the working copy's PDF for rendering (`reshape`); the opened `doc` keeps its identity (`hash`)
    pub(crate) base_doc: Option<Doc>,
}

impl PdfFile {
    /// Read a PDF as file `id` into the project: its markups, scales, sheet names, layers and columns join `store`
    /// (`store.load`), with the store's id sequence.
    pub(crate) fn read(id: &str, name: &str, bytes: &[u8], store: &mut cc_markup::model::Store) -> Result<PdfFile, String> {
        let doc = pdfread::open(bytes)?;
        let pages = pdfread::pages(&doc);
        if pages.is_empty() {
            return Err("the PDF has no pages".into());
        }
        // MarkupCraft's reading of the same file (a file it cannot read still shows as a plan set)
        // the title block's text too (sheet numbers and names, as 0.5's openPdf reads them)
        let opts = cc_io_markup::read::OpenOpts { file_id: id.into(), name: name.to_string(), read_text: true };
        let (page_keys, annots_drawn, page_views, remove_refs, recs, blank, bookmarks, shell) =
            match cc_io_markup::read::open_pdf(&mut store.env, bytes, &opts) {
                Ok(r) => {
                    let names = r
                        .sheet_names
                        .iter()
                        .map(|(k, (n, t))| (k.clone(), cc_markup::model::SheetName { number: n.clone(), title: t.clone() }))
                        .collect();
                    store.load(r.markups.clone(), r.calibrations.clone(), names, Some(&r.layers), Some(&r.columns));
                    // the file's field records (records.js): page index → the sheet key the store names it by
                    let recs: Vec<cc_markup::records::Record> = r
                        .records
                        .iter()
                        .filter_map(|(rec, page)| {
                            let key = r.pages.get(*page as usize).map(|p| p.key.clone())?;
                            let mut rec = rec.clone();
                            rec.sheet = key;
                            Some(rec)
                        })
                        .collect();
                    store.load_records(recs);
                    (
                        r.pages.iter().map(|p| p.key.clone()).collect(),
                        r.pages.iter().map(|p| p.annot_mode == "disable").collect(),
                        r.pages.iter().map(|p| (p.view, p.rotate)).collect(),
                        r.remove_refs.clone(),
                        r.pages.clone(),
                        r.blank.clone(),
                        r.bookmarks.clone(),
                        r.shell.clone(),
                    )
                }
                Err(_) => (Vec::new(), Vec::new(), Vec::new(), indexmap::IndexSet::new(), Vec::new(), None, Vec::new(), None),
            };
        Ok(PdfFile {
            id: id.to_string(),
            name: name.to_string(),
            doc,
            pages,
            bytes: std::sync::Arc::new(bytes.to_vec()),
            page_keys,
            annots_drawn,
            page_views,
            remove_refs,
            recs,
            blank,
            bookmarks,
            bookmarks_edited: false,
            shell,
            cad: None,
            base_work: None,
            base_doc: None,
        })
    }

    /// markupcraft.js `applySheetNames` for page `i`: `sheetInfo` of its label and title block with the number and
    /// title typed by hand (undoable, in the store).
    pub fn info(&self, store: &cc_markup::model::Store, i: usize) -> cc_io_markup::read::SheetInfo {
        let rec = self.recs.get(i);
        let manual = store.sheet_names.get(&self.key_of(i)).map(|n| (n.number.clone(), n.title.clone()));
        cc_io_markup::read::sheet_info(rec.map(|r| r.info.label.as_str()), &self.name, i, rec.and_then(|r| r.tb.as_ref()), manual.as_ref())
    }

    /// The sheet number TakeoffCraft's `sheetTitle` (pdfset.js) shows for page `i`: a drawing's sheet label
    /// (`cadset.js` sets `page.number = label`; open_cad_file kept it in the store's sheet names), else the PDF
    /// page's own /PageLabels number (`page.number`; empty when the page has none).
    pub fn sheet_number(&self, store: &cc_markup::model::Store, i: usize) -> String {
        if self.cad.is_some()
            && let Some(n) = store.sheet_names.get(&self.key_of(i)).map(|n| n.number.clone()).filter(|n| !n.is_empty())
        {
            return n;
        }
        self.pages.get(i).map(|p| p.number.clone()).unwrap_or_default()
    }

    /// The name TakeoffCraft's sheet list gives page `i` (pdfset.js `sheetTitle`): the sheet number when it has one
    /// ("K-101" for a drawing's layout, the PDF's own page label), else "<file>, page N" (with the file's name when
    /// several files are open).
    pub fn takeoff_title(&self, store: &cc_markup::model::Store, i: usize, multi_file: bool) -> String {
        let number = self.sheet_number(store, i);
        let page = serde_json::json!({
            "index": i,
            "number": if number.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(number) },
        });
        cc_io_takeoff::pdf::sheet_title(&self.name, &page, multi_file)
    }

    /// Page `i`'s title (`s.page.title`).
    pub fn title(&self, store: &cc_markup::model::Store, i: usize) -> String {
        self.info(store, i).title
    }

    /// The file's SHA-256 (TakeoffCraft knows a sheet as "<hash>:<page>").
    pub fn hash(&self) -> &str {
        &self.doc.hash
    }

    pub(crate) fn key_of(&self, i: usize) -> String {
        self.page_keys.get(i).cloned().unwrap_or_else(|| format!("{}:{i}", self.id))
    }

    pub(crate) fn badge_of(&self, i: usize) -> f64 {
        self.page_views.get(i).map_or(9.0, |(v, _)| ((v[2] - v[0]).hypot(v[3] - v[1]) / 160.0).clamp(7.0, 18.0))
    }

    /// markupcraft.js `bake(f, lib, {rot})`: the marked-up copy of this file; `rot` (page index, degrees) turns the text
    /// of that page's markups to read upright on a page being rotated.
    pub(crate) fn bake(
        &self,
        store: &cc_markup::model::Store,
        now: f64,
        rot: Option<(usize, f64)>,
        links: &[(cc_markup::link::LinkSheet, String, usize)],
    ) -> Result<(String, Vec<u8>), String> {
        self.bake_with(store, now, rot, links, cc_io_markup::write::Flatten::None).map(|(n, b, _)| (n, b))
    }

    /// `bake(f, lib, {flatten, rot})`: as [`PdfFile::bake`], with the markups `flatten` names drawn into the pages; the
    /// writer's report too.
    pub(crate) fn bake_with(
        &self,
        store: &cc_markup::model::Store,
        now: f64,
        rot: Option<(usize, f64)>,
        links: &[(cc_markup::link::LinkSheet, String, usize)],
        flatten: cc_io_markup::write::Flatten,
    ) -> Result<(String, Vec<u8>, cc_io_markup::write::Report), String> {
        let list: Vec<cc_markup::link::LinkSheet> = links.iter().map(|l| l.0.clone()).collect();
        let mut link_pages: Vec<(String, f64)> = Vec::new();
        let sheet_name = |k: &str| store.sheet_names.get(k).map(|n| serde_json::json!({ "number": n.number, "title": n.title }));
        let pages = (0..self.pages.len())
            .map(|i| {
                let key = self.key_of(i);
                let cal = store.calibrations.get(&key).cloned();
                cc_io_markup::write::WritePage {
                    index: i,
                    markups: store
                        .on_sheet(&key)
                        .into_iter()
                        .map(|m| {
                            let mut m = m.clone();
                            if let Some((_, r)) = rot.filter(|(p, _)| *p == i && !m.locked) {
                                m.rot = r;
                            }
                            m
                        })
                        .collect(),
                    cal_cleared: cal.is_none(),
                    cal,
                    cal_json: None,
                    badge: self.badge_of(i),
                    sheet_name: sheet_name(&key),
                    legends: store
                        .on_sheet(&key)
                        .into_iter()
                        .filter(|m| m.kind == "legend")
                        .map(|m| (m.id.clone(), crate::markupedit::legend_of(store, m)))
                        .collect(),
                }
            })
            .collect();
        // linkPage(link): the page of this file a link names (links to another file's sheets are not written)
        for i in 0..self.pages.len() {
            for m in store.on_sheet(&self.key_of(i)) {
                if m.link.is_empty() || link_pages.iter().any(|(l, _)| *l == m.link) {
                    continue;
                }
                if let Some((_, fid, pi)) = cc_markup::link::link_target(&m.link, &list).and_then(|k| links.get(k))
                    && *fid == self.id
                {
                    link_pages.push((m.link.clone(), *pi as f64));
                }
            }
        }
        let renamed = (0..self.pages.len()).any(|i| store.sheet_names.get(&self.key_of(i)).is_some_and(|n| !n.number.is_empty()));
        let labels = renamed.then(|| {
            (0..self.pages.len())
                .map(|i| {
                    let n = store.sheet_names.get(&self.key_of(i)).map(|n| n.number.clone()).filter(|n| !n.is_empty());
                    let l = self.pages.get(i).map(|p| p.label.clone()).filter(|l| !l.is_empty());
                    serde_json::Value::String(n.or(l).unwrap_or_else(|| (i + 1).to_string()))
                })
                .collect()
        });
        let layers = store
            .layer_names()
            .into_iter()
            .map(|n| {
                let st = store.layer_state(&n);
                cc_io_markup::write::LayerIn { name: serde_json::Value::String(n), hidden: st.hidden, locked: st.locked, color: st.color }
            })
            .collect();
        // the records of this file's sheets, by page index (records.js packRecords; another file's records are left out)
        let mut rec_idx: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
        for i in 0..self.pages.len() {
            rec_idx.insert(self.key_of(i), i as f64);
        }
        let recs: Vec<cc_markup::records::Record> = store.records.values().filter(|r| rec_idx.contains_key(&r.sheet)).cloned().collect();
        let records = cc_markup::records::pack_records(&recs, &|k| rec_idx.get(k).copied().unwrap_or(-1.0));
        let opts = cc_io_markup::write::WriteOpts {
            pages,
            remove_refs: self.remove_refs.clone(),
            labels,
            layers,
            columns: Some(cc_markup::columns::columns_to_value(&store.columns)),
            link_pages,
            now_ms: now,
            flatten,
            bookmarks: self.bookmarks_edited.then(|| self.bookmarks.clone()),
            records,
            shell: self.shell.clone(),
        };
        // the working copy with the page-content edits when there are any (base-ui.js `bytesFor`), else the file as opened
        let src = self.base_work.as_deref().unwrap_or(&self.bytes);
        let (pdf, report) = cc_io_markup::write::write_marked_up(src, &opts)?;
        let stem = self.name.rsplit_once('.').map_or(self.name.as_str(), |(a, _)| a);
        Ok((format!("{stem}-marked.pdf"), pdf, report))
    }
}

/// One open PDF plan set (one or several files).
pub struct PdfView {
    /// the open file (its sheets are the ones shown); `others` are the rest of the project, in the order opened
    pub cur: PdfFile,
    pub others: Vec<PdfFile>,
    file_seq: usize,
    pub page: usize,
    /// screen pixels (points of the UI) per PDF point
    pub(crate) zoom: f64,
    /// the page's top-left corner, from the view's top-left
    pub(crate) pan: Vec2,
    pub(crate) fitted: bool,
    /// the texture, the page it shows and the scale it was rendered at
    pub(crate) tex: Option<(egui::TextureHandle, usize, f64)>,
    /// how long the last render took (ms)
    pub render_ms: f64,
    pub error: Option<String>,
    /// the plan set's markups (read back with MarkupCraft's openPdf; the tools add to it with undo)
    pub store: cc_markup::model::Store,
    /// MarkupCraft's drawing tools
    pub tools: crate::markuptools::MarkupTools,
    /// the Page content tool (0.16.0 `base-ui.js`, MRK-003)
    pub baseui: crate::baseui::BaseUi,
    /// the Copy area tool (0.16.0 `areacopy-ui.js`, MRK-006)
    pub areacopy: crate::markuparea::AreaCopy,
    /// the sheet edits the working copy was last built from (`base-ui.js` `rebuild`)
    pub(crate) base_built: Vec<(usize, cc_io_markup::base_edit::BaseState)>,
    /// "markup" or "takeoff": which app's tools the sheet view has
    pub mode: &'static str,
    /// TakeoffCraft's takeoff of this plan set
    pub takeoff: crate::takeofftools::TakeoffMode,
    /// TakeoffCraft's following of someone's view (`live-follow.js` attachFollow: Follow/Stop in the people list)
    pub follow: cc_takeoff::live_follow::FollowTracker,
    /// MarkupCraft in a Studio Live session (markuplive.rs): Undo / Redo asked for (Some(redo)), what the session's can
    /// do, the Live button pressed
    pub live_on: bool,
    pub live_req: Option<bool>,
    pub live_can: (bool, bool),
    pub want_live: bool,
    /// File › New on the sheet view (0.16.0 `blank-ui.js` `newBlank`): the host opens the New blank pages dialog
    pub want_new: bool,
    /// the Sheets list grouped by paper size (`ST.bySize`, sheet-list-ui.js)
    /// the Sheets list grouped by paper size (TakeoffCraft 0.11, sheet-list-ui.js)
    pub by_size: bool,
    /// draw the markups over the sheet
    pub show_markups: bool,
    /// the last primary press (time, screen point): a second one close by is a double-click (`e.detail`)
    last_press: Option<(f64, [f64; 2])>,
    /// a fixed clock for new markups' ids and dates (`markup.clock`; scripts and parity runs), else the wall clock
    pub clock: Option<f64>,
    /// the zone local-time fields are written in (the XLSX / BCF zip dates, list dates): the machine's, or a fixed
    /// offset (`app.tz`; scripts and tests)
    pub zone: cc_clock::Zone,
    /// the Properties panel's text fields while typed in: key → (value when typing began, text)
    pub edits: std::collections::HashMap<String, (String, String)>,
    /// Compare sheets by changed lines, and the old sheet picked for it
    pub cmp: crate::markupcompare::Compare,
    pub cmp_pick: String,
    /// the clipboard (clip.js: this window's copy) and the run of "beside the copy" pastes on one sheet
    pub clip: Option<cc_markup::clip::Clip>,
    pub(crate) paste_run: (String, u32),
    /// the last copied page content (content-clip.js, 0.7.1 71.6: `ST.contentClip`), kept in memory for pastes
    pub content_clip: Option<serde_json::Value>,
    /// the last copied area (areacopy-ui.js `ST.areaClip`), kept in memory for pastes (the shared store has AREA_KEY)
    pub area_clip: Option<serde_json::Value>,
    /// the values shared with this user's other windows (0.5's localStorage: the copied area's AREA_KEY)
    pub shared: Option<crate::SharedStore>,
    /// the picture key "Replace picture…" asked for (the host's picker opens; the choice replaces its picture)
    pub(crate) base_pick_key: Option<String>,
    /// a press with a stamp tool made from a selection (a content clip or clip items): where it began, user and screen
    pub(crate) stamp_press: Option<([f64; 2], [f64; 2])>,
    /// where the pointer is over the sheet (PDF user space), None when it is elsewhere (Ctrl+V pastes there)
    pub pointer: Option<[f64; 2]>,
    /// the touch path on the sheet (`pointer-ui.js`, MRK-012): the fingers down, the pinch, the deferred tap, the
    /// held-still finger and `touchMode`
    pub touch: crate::markup_touch::Touch,
    /// `PadDetector` of the wheel handler: a trackpad's two-finger swipe pans, a wheel or a pinch zooms
    wheel_pad: cc_markup::wheel_pad::PadDetector,
    /// the view's size (points) the last time it was drawn (None before that)
    pub(crate) view_size: Option<Vec2>,
    /// the right panel's tab: props, list, punch, chest, compare
    pub tab: &'static str,
    /// the Markups list's filters and order
    pub list: crate::markupedit::ListState,
    /// replies being typed, by markup id
    pub(crate) reply_drafts: std::collections::HashMap<String, String>,
    /// the dialog open over the sheet (sheet name, pages)
    pub dlg: Option<crate::markupedit::Dialog>,
    /// files an action made (exports, extracted pages), waiting for the host's save
    pub outbox: Vec<(String, Vec<u8>)>,
    /// a file the person is to pick for an action (`insert-pdf`, `picture`, `photo`, `chest-import`), handled by the host
    pub want_pick: Option<&'static str>,
    /// pictures on the screen (image markups, the stamp's picture): texture by a hash of the data URL (None = unreadable)
    pub(crate) pics: std::collections::HashMap<u64, Option<egui::TextureHandle>>,
    /// sheets left by following a link (Alt+← goes back)
    pub back_stack: Vec<String>,
    /// TakeoffCraft's revision overlay: the old sheet's red ink (its key, the texture, its pixels per unit, its display
    /// transform), the changes found, the scales-differ question of Move takeoff here (old, new)
    pub(crate) tk_tint: Option<(String, egui::TextureHandle, f64, cc_takeoff::geom::M6)>,
    pub(crate) tk_mask: Option<egui::TextureHandle>,
    pub(crate) tk_scale_ask: Option<(String, String)>,
    /// TakeoffCraft's 3D check view (in place of the sheet while open)
    pub d3: Option<crate::takeoff3d::D3>,
    /// MarkupCraft's Find panel and the text read from the sheets; the Find / bookmark / columns windows
    pub find: crate::markupfind::FindState,
    pub fdlg: Option<crate::markupfind::FDialog>,
    /// MarkupCraft's Batch links (markupbatch.rs): the sheet list, the plan and the window
    pub batch: crate::markupbatch::BatchState,
    /// MarkupCraft's Issues panel state (markupissues.rs)
    pub issues: crate::markupissues::IssueState,
    /// who this window follows in a Live session (`attachFollow`'s tracker)
    pub markup_follow: cc_markup::live_follow::FollowTracker,
    /// the split-view pane state (`viewports.rs`; `markup.split`)
    pub split: cc_markup::viewports::Split,
    /// MarkupCraft's Field tab (field-ui.js): the open record, filters and placing mode
    pub field: crate::markupfield::FieldState,
    /// MarkupCraft's Tasks tab (tasks-ui.js): filters, the task dialog and the project's auto-close setting
    pub tasks: crate::markuptasks::TasksState,
    /// The Tasks/Notes tabs' tools (tasks-ui.js, MRK-008): redline, permit, progress, HAZOP, voice/decisions
    pub notestools: crate::markupnotestools::NotesToolsState,
    /// what a panel or window says after the last command (the Find count line, a window's text): for the trace
    pub note: String,
    /// what the host is to do next (show a PDF to print, close the set)
    pub host_act: Option<crate::markupslip::HostAct>,
}

impl std::fmt::Debug for PdfView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfView").field("name", &self.cur.name).field("pages", &self.cur.pages.len()).field("page", &self.page).finish()
    }
}

/// A page's paper size as MarkupCraft reads it (pagesize.js): the rotation applied, the user unit and the 2 mm
/// tolerance.
pub(crate) fn page_size_of(p: &cc_io_takeoff::pdfread::PageInfo) -> cc_markup::pagesize::PageSize {
    let turned = (p.rotate % 180.0) != 0.0;
    let (w, h) = if turned { (p.height, p.width) } else { (p.width, p.height) };
    cc_markup::pagesize::page_size(w, h, if p.user_unit > 0.0 { p.user_unit } else { 1.0 }, cc_markup::pagesize::DEFAULT_TOL_MM)
}

/// A page's paper size as TakeoffCraft reads it (pagesize.js): the rotation applied, the user unit and the 2 mm
/// tolerance.
pub(crate) fn takeoff_page_size_of(p: &cc_io_takeoff::pdfread::PageInfo) -> cc_takeoff::pagesize::PageSize {
    let turned = (p.rotate % 180.0) != 0.0;
    let (w, h) = if turned { (p.height, p.width) } else { (p.width, p.height) };
    cc_takeoff::pagesize::page_size(w, h, if p.user_unit > 0.0 { p.user_unit } else { 1.0 }, cc_takeoff::pagesize::DEFAULT_TOL_MM)
}

/// The render scale for a zoom: half-octave steps (so small zooms do not re-render), capped by `MAX_SIDE`.
pub fn render_scale(zoom_px: f64, page_w: f64, page_h: f64) -> f64 {
    let step = (zoom_px.max(1e-3).log2() * 2.0).ceil() / 2.0;
    let s = 2f64.powf(step);
    let cap = MAX_SIDE / page_w.max(page_h).max(1.0);
    // and the renderer's pixel budget (a large sheet zoomed in on a few words would be refused)
    let budget = (cc_takeoff::matcher::MAX_PIXELS as f64 * 0.98 / (page_w.max(1.0) * page_h.max(1.0))).sqrt();
    s.min(cap).min(budget).max(0.05)
}

/// `view.zoomAt(f, x, y)`: zoom by `f` about the stage point `at`, keeping that point where it is (the pan is the
/// page's top-left, the same stage pixels).
fn zoom_about(pan: &mut Vec2, zoom: &mut f64, at: Vec2, f: f64) {
    if !(f.is_finite() && f > 0.0) || (f - 1.0).abs() < 1e-12 {
        return;
    }
    let nz = (*zoom * f).clamp(ZOOM_MIN, ZOOM_MAX);
    let k = (nz / *zoom) as f32;
    *pan = at - (at - *pan) * k;
    *zoom = nz;
}

impl PdfView {
    /// Open the bytes as a PDF (no scripts, no forms: the page tree and content only).
    pub fn open(name: &str, bytes: &[u8]) -> Result<PdfView, String> {
        let mut store = cc_markup::model::Store::new();
        let cur = PdfFile::read("f1", name, bytes, &mut store)?;
        let mut issues = crate::markupissues::IssueState::default();
        if let Some(sh) = cur.shell.as_ref() {
            if let Some(h) = sh.get("issues") {
                issues.history = h.clone();
            }
        }
        let mut takeoff = crate::takeofftools::TakeoffMode::new(cur.hash());
        takeoff.add_file(cur.hash(), name, bytes.len(), cur.pages.len());
        page_infos(&mut takeoff, &cur);
        Ok(PdfView {
            store,
            tools: crate::markuptools::MarkupTools::default(),
            baseui: crate::baseui::BaseUi::default(),
            areacopy: crate::markuparea::AreaCopy::default(),
            base_built: Vec::new(),
            mode: "markup",
            takeoff,
            follow: cc_takeoff::live_follow::FollowTracker::default(),
            live_on: false,
            live_req: None,
            live_can: (false, false),
            want_live: false,
            want_new: false,
            cur,
            others: Vec::new(),
            file_seq: 1,
            show_markups: true,
            by_size: false,
            last_press: None,
            clock: None,
            zone: cc_clock::Zone::System,
            edits: std::collections::HashMap::new(),
            cmp: crate::markupcompare::Compare::default(),
            cmp_pick: String::new(),
            clip: None,
            paste_run: (String::new(), 0),
            content_clip: None,
            area_clip: None,
            shared: None,
            base_pick_key: None,
            stamp_press: None,
            pointer: None,
            touch: crate::markup_touch::Touch::default(),
            wheel_pad: cc_markup::wheel_pad::PadDetector::new(),
            view_size: None,
            tab: "props",
            list: crate::markupedit::ListState::default(),
            reply_drafts: std::collections::HashMap::new(),
            dlg: None,
            outbox: Vec::new(),
            want_pick: None,
            pics: std::collections::HashMap::new(),
            back_stack: Vec::new(),
            tk_tint: None,
            tk_mask: None,
            tk_scale_ask: None,
            d3: None,
            find: crate::markupfind::FindState::default(),
            fdlg: None,
            batch: crate::markupbatch::BatchState::default(),
            issues,
            markup_follow: Default::default(),
            split: Default::default(),
            field: crate::markupfield::FieldState::default(),
            tasks: crate::markuptasks::TasksState::default(),
            notestools: crate::markupnotestools::NotesToolsState::default(),
            note: String::new(),
            host_act: None,
            page: 0,
            zoom: 1.0,
            pan: Vec2::ZERO,
            fitted: false,
            tex: None,
            render_ms: 0.0,
            error: None,
        })
    }

    /// Another PDF joins the project (markupcraft.js / takeoffcraft.js Open with a plan set open): file "f<n>", its
    /// markups into the same store, its sheets into TakeoffCraft's file list; it becomes the open file.
    pub fn add_file(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.tick();
        let id = format!("f{}", self.file_seq.saturating_add(1));
        let f = PdfFile::read(&id, name, bytes, &mut self.store)?;
        self.file_seq = self.file_seq.saturating_add(1);
        self.takeoff.add_file(f.hash(), name, bytes.len(), f.pages.len());
        page_infos(&mut self.takeoff, &f);
        self.others.push(f);
        self.switch(self.others.len() - 1);
        self.go(0);
        Ok(())
    }

    /// TakeoffCraft's open of a DWG / DXF (0.7 TD.1, TD.6): the drawing's sheets are drawn as a vector PDF
    /// (`cad_sheets_pdf`) and join the plan set as a file of their own, named by the CAD file. Its sheet labels are the
    /// drawing's ("Model", "K-101"); marks, the marked PDF and the sheet list then work as on any plan set.
    pub fn open_cad_file(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let hash = pdfread::sha256_hex(bytes);
        let set = cc_takeoff::cadset::open_cad_default(bytes, name, &hash)?;
        let n = set.get("cad").and_then(|c| c.get("sheets")).and_then(serde_json::Value::as_array).map_or(0, Vec::len);
        if n == 0 {
            return Err(cc_takeoff::i18n::t("cad.warn.empty"));
        }
        let indexes: Vec<usize> = (0..n).collect();
        let made = cc_io_takeoff::cadpdf::cad_sheets_pdf(&set, &indexes);
        let labels = cc_io_takeoff::cadpdf::cad_sheet_labels(&set, &indexes);
        let id = format!("f{}", self.file_seq.saturating_add(1));
        let mut f = PdfFile::read(&id, name, &made.bytes, &mut self.store)?;
        let pdf_hash = f.hash().to_string();
        let mut set = set;
        if let Some(o) = set.as_object_mut() {
            o.insert("hash".into(), serde_json::Value::String(pdf_hash));
        }
        f.cad = Some(set);
        self.file_seq = self.file_seq.saturating_add(1);
        self.takeoff.add_file(f.hash(), name, bytes.len(), f.pages.len());
        page_infos(&mut self.takeoff, &f);
        for (i, label) in labels.iter().enumerate() {
            if let Some(key) = f.page_keys.get(i) {
                self.store.sheet_names.insert(key.clone(), cc_markup::model::SheetName { number: label.clone(), title: String::new() });
            }
        }
        // files-ui.js applyDrawingScales (agents.js drawingScales): the scales the drawing gives its sheets, one undo
        // step; opening a drawing leaves a clean takeoff clean
        if let Some(set) = f.cad.as_ref() {
            let map = cc_takeoff::cad_ui::drawing_scales(set, &self.takeoff.tk.state);
            if let Some(o) = map.as_object().filter(|m| !m.is_empty()) {
                let was_clean = !self.takeoff.tk.dirty();
                let file_name = set.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                let label = cc_takeoff::i18n::tf("cad.scale.undo", &[("file", cc_takeoff::i18n::F::S(file_name))]);
                // files-ui.js applyDrawingScales is a UI action with no error path; here the refusal (a read-only
                // takeoff, a cap) is typed, so it is shown where the window shows a takeoff's message, never swallowed
                match self.takeoff.tk.set_scales(o, Some(label.as_str())) {
                    Ok(_) => {
                        if was_clean && self.takeoff.tk.dirty() {
                            self.takeoff.tk.mark_saved();
                        }
                    }
                    Err(e) => self.takeoff.message = e,
                }
            }
        }
        self.others.push(f);
        self.switch(self.others.len().saturating_sub(1));
        self.go(0);
        Ok(())
    }

    /// Studio Live (markuplive.rs): a file of the plan set a host shares, opened under the host's file id; its own
    /// annotations are not read in (the markups come from the session: markupcraft.js `openFiles(…, {ids, keepMarkups})`).
    pub fn add_shared(&mut self, id: &str, name: &str, bytes: &[u8]) -> Result<(), String> {
        if self.files().iter().any(|f| f.id == id) {
            return Ok(());
        }
        let mut scratch = cc_markup::model::Store::new();
        let f = PdfFile::read(id, name, bytes, &mut scratch)?;
        let n = id.trim_start_matches('f').parse::<usize>().unwrap_or(0);
        self.file_seq = self.file_seq.max(n);
        self.takeoff.add_file(f.hash(), name, bytes.len(), f.pages.len());
        page_infos(&mut self.takeoff, &f);
        self.others.push(f);
        self.others.sort_by_key(|f| f.id.trim_start_matches('f').parse::<usize>().unwrap_or(0));
        Ok(())
    }

    /// Studio Live: a new plan set from the files a host shares (under the host's ids), markups from the session.
    pub fn open_shared(files: &[(String, String, Vec<u8>)]) -> Result<PdfView, String> {
        let ((id0, name0, bytes0), rest) = files.split_first().ok_or("the session shares no PDF")?;
        let mut p = PdfView::open(name0, bytes0)?;
        if id0 != "f1" {
            let mut scratch = cc_markup::model::Store::new();
            p.cur = PdfFile::read(id0, name0, bytes0, &mut scratch)?;
            p.file_seq = id0.trim_start_matches('f').parse::<usize>().unwrap_or(1);
        }
        for (id, name, bytes) in rest {
            p.add_shared(id, name, bytes)?;
        }
        p.fitted = false;
        p.tex = None;
        Ok(p)
    }

    /// TakeoffCraft's view of the sheet on screen (its key, the pick distances), and a sheet it asked to go to.
    pub fn sync_takeoff(&mut self) {
        if let Some(to) = self.takeoff.goto.take()
            && let Some((hash, idx)) = to.split_once(':')
        {
            let target = self.files().into_iter().find(|f| f.hash() == hash).map(|f| f.id.clone());
            if let (Some(id), Ok(i)) = (target, idx.parse::<usize>()) {
                self.go_file(&id, i);
            }
        }
        self.takeoff.open_files = self.files().into_iter().map(|f| f.hash().to_string()).collect();
        self.takeoff.cur_sheet = self.takeoff.sheet(self.page);
        self.takeoff.px = 1.0 / self.zoom;
        let tr = self.cur.pages.get(self.page).map_or([1.0, 0.0, 0.0, -1.0, 0.0, 0.0], |p| p.transform);
        self.takeoff.arc_sign = crate::markuparc::tkarc::handedness(&[tr[0], tr[1], tr[2], tr[3]]);
        // the drawing's set for "Pick lines" (cad-geom-ui.js), collected when the sheet or layer panel changed
        self.takeoff.geom_cad = self.cur.cad.clone().map(|s| (s, self.page));
        if self.takeoff.tool == "cadgeom"
            && let Some((set, idx)) = self.takeoff.geom_cad.clone()
        {
            let key = self.takeoff.sheet(idx);
            self.takeoff.geom.refresh(&set, idx, &key);
        }
        // the takeoff's autosave document (takeoffcraft.js `autosave.doc` + its model change hook): the copy is written
        // when the takeoff differs from its journal and the wait is due
        let files: Vec<(String, f64)> = self.files().iter().map(|f| (f.name.clone(), f.bytes.len() as f64)).collect();
        self.takeoff.autosave_tick(cc_clock::now_ms(), &files);
    }

    /// The open page's transform into screen pixels for a view whose rect starts at `view_min`: PDF user (x, y) →
    /// screen. App-level overlays (the live presence) read it with the view's own rect; None without a page.
    pub fn page_at(&self, view_min: egui::Pos2) -> Option<Box<dyn Fn(f64, f64) -> egui::Pos2 + '_>> {
        let info = self.cur.pages.get(self.page)?;
        let tr = info.transform;
        let z = self.zoom;
        let o = view_min + self.pan;
        Some(Box::new(move |x, y| {
            let (vx, vy) = pdfread::to_viewport(&tr, x, y);
            o + Vec2::new((vx * z) as f32, (vy * z) as f32)
        }))
    }

    /// Make one of the other files the open one (its first sheet).
    pub fn switch(&mut self, j: usize) {
        if let Some(o) = self.others.get_mut(j) {
            std::mem::swap(&mut self.cur, o);
            // keep the others in the order they were opened
            self.others.sort_by_key(|f| f.id.trim_start_matches('f').parse::<usize>().unwrap_or(0));
            self.page = 0;
            self.fitted = false;
            self.tex = None;
            self.takeoff.set_file(self.cur.hash());
            self.tools.cancel();
        }
    }

    /// The project's files in the order they were opened (the open one among them).
    pub fn files(&self) -> Vec<&PdfFile> {
        let mut v: Vec<&PdfFile> = std::iter::once(&self.cur).chain(self.others.iter()).collect();
        v.sort_by_key(|f| f.id.trim_start_matches('f').parse::<usize>().unwrap_or(0));
        v
    }

    /// Open file `id`'s page `i` (0-based).
    pub fn go_file(&mut self, id: &str, i: usize) {
        if self.cur.id != id
            && let Some(j) = self.others.iter().position(|f| f.id == id)
        {
            self.switch(j);
        }
        self.page = usize::MAX;
        if i < self.cur.pages.len() {
            self.page = i;
        } else {
            self.page = 0;
        }
        self.fitted = false;
    }

    /// The open page's rotation as MarkupCraft sees it (`view.seenRotate`).
    pub fn page_rot(&self) -> f64 {
        self.cur.page_views.get(self.page).map_or(0.0, |v| v.1)
    }

    /// `badgeFor(key)`: the count badge size of a page.
    pub fn badge_of(&self, i: usize) -> f64 {
        self.cur.badge_of(i)
    }

    /// A PDF point → the view's screen pixels (from the page's top-left; what "moved" and window direction use).
    pub fn screen_of(&self, p: [f64; 2]) -> [f64; 2] {
        let tr = self.cur.pages.get(self.page).map_or([1.0, 0.0, 0.0, -1.0, 0.0, 0.0], |i| i.transform);
        let (x, y) = pdfread::to_viewport(&tr, p[0], p[1]);
        [x * self.zoom, y * self.zoom]
    }

    /// Screen pixels (from the page's top-left) → PDF user space.
    pub fn user_of(&self, s: [f64; 2]) -> [f64; 2] {
        let tr = self.cur.pages.get(self.page).map_or([1.0, 0.0, 0.0, -1.0, 0.0, 0.0], |i| i.transform);
        let (x, y) = pdfread::to_pdf(&tr, s[0] / self.zoom, s[1] / self.zoom);
        [x, y]
    }

    /// Set the zoom exactly (screen pixels per PDF point; scripts and parity runs).
    pub fn set_zoom(&mut self, z: f64) {
        self.zoom = z.clamp(ZOOM_MIN, ZOOM_MAX);
        self.fitted = true;
        self.tools.px = 1.0 / self.zoom;
        self.takeoff.px = 1.0 / self.zoom;
    }

    /// The clock new markups are stamped with.
    pub(crate) fn tick(&mut self) {
        let now = self
            .clock
            .unwrap_or_else(|| web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64));
        self.store.env.now_ms = now;
        self.store.env.zone = self.zone;
    }

    /// A press with the markup tool at `q` (screen `s`).
    pub fn gesture_down(&mut self, q: [f64; 2], s: [f64; 2], shift: bool, dbl: bool) {
        if self.tools.tool == "content" && self.mode != "takeoff" {
            self.base_down(q, s, shift, dbl);
            return;
        }
        if self.tools.tool == "areacopy" && self.mode != "takeoff" {
            self.area_down(s);
            return;
        }
        // a stamp tool made from a selection (items or page content) places it where the click is (draw-ui.js finishBox)
        if self.mode != "takeoff"
            && self.tools.tool == "stamp"
            && self.tools.preset.as_ref().is_some_and(|p| p.get("content").is_some() || p.get("items").is_some())
        {
            self.stamp_press = Some((q, s));
            return;
        }
        if self.cmp.aligning.is_some() {
            // Compare › Align by two points takes the clicks
            self.align_click(q);
            return;
        }
        self.tick();
        let key = self.sheet_key();
        let badge = self.badge_of(self.page);
        self.tools.rot = self.page_rot();
        // the Field tab's placing mode takes the next click; a click on a pin with the Select tool picks its record
        if self.field.placing.is_some() {
            self.field_place(q);
            return;
        }
        if !dbl
            && self.tools.tool == "select"
            && let Some(id) = self.field_pin_hit(s)
        {
            self.field_select(&id, true, true);
            return;
        }
        self.tools.down(&mut self.store, &key, badge, q, s, shift, dbl);
        if dbl {
            self.tools.dblclick(&mut self.store, &key);
            // pointer-ui.js dblclick: with Select an unlocked markup under the double-click opens its editor (the
            // mouse form of the touch long press); the JS form-field branch has no 'fill' tool here (Forms panel)
            if self.tools.tool == "select" && self.tools.editing.is_none() {
                let hit = {
                    let list: Vec<&cc_markup::model::Markup> =
                        self.store.every_on(&key).into_iter().filter(|m| self.store.open(m)).collect();
                    cc_markup::geom::pick(&list, q, self.tools.tolerance(), &|m| self.env_of(m)).filter(|m| !m.locked).map(|m| m.id.clone())
                };
                if let Some(id) = hit
                    && let Some(m) = self.store.get(&id).cloned()
                {
                    // what the second press began is dropped, as onUp would have (the dblclick fires after pointerup)
                    self.tools.cancel_drag();
                    self.tools.sel = vec![id];
                    self.tools.start_edit(m, false);
                }
            }
        }
    }

    /// The release.
    pub fn gesture_up(&mut self, q: [f64; 2], s: [f64; 2], shift: bool) {
        if self.tools.tool == "content" && self.mode != "takeoff" {
            self.base_up(q, s, shift);
            return;
        }
        if self.tools.tool == "areacopy" && self.mode != "takeoff" {
            self.area_up(s);
            return;
        }
        if let Some((a, s0)) = self.stamp_press.take() {
            let moved = (s[0] - s0[0]).hypot(s[1] - s0[1]) > 4.0;
            let center = if moved { [(a[0] + q[0]) / 2.0, (a[1] + q[1]) / 2.0] } else { a };
            if let Some(preset) = self.tools.preset.clone() {
                self.place_stamp_tool(&preset, center);
            }
            self.base_sync();
            return;
        }
        self.tick();
        let key = self.sheet_key();
        let badge = self.badge_of(self.page);
        let me = &*self;
        let (zoom, tr) = (me.zoom, me.cur.pages.get(me.page).map_or([1.0, 0.0, 0.0, -1.0, 0.0, 0.0], |i| i.transform));
        let to_user = move |s: [f64; 2]| {
            let (x, y) = pdfread::to_pdf(&tr, s[0] / zoom, s[1] / zoom);
            [x, y]
        };
        self.tools.up(&mut self.store, &key, badge, q, s, shift, &to_user);
    }

    /// The per-frame touch handling of the sheet view (`pointer-ui.js`'s touch listeners, MRK-012): every
    /// `egui::Event::Touch` in order (Start / Move / End / Cancel), the mouse press that turns `touchMode` off, the
    /// long-press timer and the repaint it asks for. Returns what the pointer handling below must skip this frame.
    fn touch_frame(
        &mut self,
        ctx: &egui::Context,
        events: &[egui::Event],
        time: f64,
        shift: bool,
        rect: Rect,
    ) -> crate::markup_touch::Consumed {
        use crate::markup_touch::{Consumed, Down};
        let mut consumed = Consumed::default();
        self.tools.px = 1.0 / self.zoom;
        self.tools.rot = self.page_rot();
        let mut touch_start = false;
        for ev in events {
            match ev {
                egui::Event::Touch { id, phase, pos, .. } => {
                    // localXY(e): the stage's own pixels
                    let p = [f64::from(pos.x - rect.min.x), f64::from(pos.y - rect.min.y)];
                    match phase {
                        egui::TouchPhase::Start => {
                            touch_start = true;
                            let down = Down {
                                has_page: !self.cur.pages.is_empty(),
                                // pressTool(): the view's record placing is the JS 'record' tool
                                press_tool: self.tools.press_tool() || self.field.placing.is_some(),
                                editing: self.tools.editing.is_some(),
                                aligning: self.cmp.aligning.is_some(),
                            };
                            let (step, c) = self.touch.down(id.0, p, time, shift, down);
                            consumed.merge(c);
                            self.sync_touch_mode();
                            if let Some(s) = step {
                                self.touch_act(s);
                            }
                        }
                        egui::TouchPhase::Move => {
                            let (step, c) = self.touch.mov(id.0, p);
                            consumed.merge(c);
                            if let Some(s) = step {
                                self.touch_act(s);
                            }
                        }
                        egui::TouchPhase::End | egui::TouchPhase::Cancel => {
                            let cancel = matches!(phase, egui::TouchPhase::Cancel);
                            let (steps, c) = self.touch.up(id.0, time, cancel);
                            consumed.merge(c);
                            for s in steps {
                                self.touch_act(s);
                            }
                        }
                    }
                }
                egui::Event::PointerButton { pressed: true, pos, .. } => {
                    // ST.touchMode = e.pointerType === 'touch': a real mouse press on the stage turns it off (the
                    // pointer events egui-winit emulates for the first finger follow that finger's Start event)
                    if !touch_start && rect.contains(*pos) {
                        self.touch.touch_mode = false;
                        self.sync_touch_mode();
                    }
                    touch_start = false;
                }
                _ => {}
            }
        }
        // the long press (LONG_PRESS_MS after the finger went down, still the only one and no gesture)
        if let Some((x, y)) = self.touch.long_press_due(time) {
            self.touch_long_press(x, y);
        }
        if let Some(left) = self.touch.long_press_left(time) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
        // touchMode widens the pick/grip tolerances and draws bigger pins (`ST.touchMode` / the root's is-touch)
        self.sync_touch_mode();
        consumed
    }

    /// `ST.touchMode` / the root's `is-touch` class: a finger in use widens markup picking and grips (`MarkupTools`)
    /// and the Content tool's tolerances, and draws the Field tab's pins bigger.
    fn sync_touch_mode(&mut self) {
        self.baseui.touch = self.touch.touch_mode;
        self.tools.touch = self.touch.touch_mode;
        self.field.touch = self.touch.touch_mode;
    }

    /// What one touch step does to the view (`pointer-ui.js`'s listeners and `longPress`).
    fn touch_act(&mut self, step: crate::markup_touch::Step) {
        match step {
            crate::markup_touch::Step::SecondFinger => {
                // "the second finger: drop whatever the first one started and move the view instead" (ST.drag = null)
                self.tools.cancel_drag();
                self.stamp_press = None;
            }
            crate::markup_touch::Step::Pinch { at, f, dx, dy } => {
                // view.zoomAt(g.d / ST.gesture.d, g.mid[0], g.mid[1]); view.panBy(g.mid - ST.gesture.mid)
                zoom_about(&mut self.pan, &mut self.zoom, Vec2::new(at[0] as f32, at[1] as f32), f);
                self.pan += Vec2::new(dx as f32, dy as f32);
                self.tools.px = 1.0 / self.zoom;
                self.takeoff.px = 1.0 / self.zoom;
            }
            crate::markup_touch::Step::Tap { x, y, shift, dbl } => {
                // onDown({...t.e, button: 0, detail: dbl ? 2 : 1})
                let s = [x - f64::from(self.pan.x), y - f64::from(self.pan.y)];
                let q = self.user_of(s);
                self.gesture_down(q, s, shift, dbl);
            }
            crate::markup_touch::Step::LongPress { x, y } => self.touch_long_press(x, y),
            crate::markup_touch::Step::Cancel => {
                // pointercancel: baseUi.cancel(), ST.drag = null, view.hidden = null
                self.baseui.cancel();
                self.tools.cancel_drag();
                self.stamp_press = None;
            }
        }
    }

    /// `longPress(x, y)` (pointer-ui.js): the touch form of Enter / double-click. An outline under way ends; with
    /// the Select tool a text, callout or note opens its editor, and any other markup would open the finger's context
    /// menu (not in the egui shell: right-click pans, so the markup is selected instead).
    fn touch_long_press(&mut self, x: f64, y: f64) {
        if self.tools.editing.is_some() {
            return;
        }
        self.tick();
        let key = self.sheet_key();
        if self.tools.pending_poly() {
            // ST.tap = null; finishPoly()
            self.touch.tap = None;
            self.tools.enter(&mut self.store, &key);
            return;
        }
        if self.tools.tool != "select" {
            return;
        }
        // ST.drag = null; view.hidden = null: what the pressed finger began is dropped
        self.tools.cancel_drag();
        self.stamp_press = None;
        let s = [x - f64::from(self.pan.x), y - f64::from(self.pan.y)];
        let q = self.user_of(s);
        let hit = {
            let list: Vec<&cc_markup::model::Markup> = self.store.every_on(&key).into_iter().filter(|m| self.store.open(m)).collect();
            cc_markup::geom::pick(&list, q, self.tools.tolerance(), &|m| self.env_of(m)).map(|m| (m.id.clone(), m.kind.clone(), m.locked))
        };
        let Some((id, kind, locked)) = hit else { return };
        if locked {
            return;
        }
        if crate::markuptools::text_type(&kind) || kind == "note" {
            self.tools.sel = vec![id.clone()];
            if let Some(m) = self.store.get(&id).cloned() {
                self.tools.start_edit(m, false);
            }
        } else {
            self.tools.sel = vec![id];
        }
    }

    /// The wheel on the MarkupCraft sheet (`pointer-ui.js`'s wheel listener): a trackpad's two-finger swipe pans the
    /// sheet with the fingers (`PadDetector`), a mouse wheel or a trackpad pinch zooms about the pointer. The DOM's
    /// sheet style (`wheelFactor`) is 1 (the egui shell has no input profile for MarkupCraft) and the scroll-mode
    /// column (`view.strip`) is not built here; the event's `deltaMode` multipliers and ctrl pinch are as the JS.
    fn wheel_frame(&mut self, hover: Option<Pos2>, rect: Rect, events: &[egui::Event], time: f64) {
        // the listener is on the stage: a wheel with the pointer elsewhere is not ours
        let Some(hover) = hover.filter(|p| rect.contains(*p)) else { return };
        let at = Vec2::new(hover.x - rect.min.x, hover.y - rect.min.y);
        let mut had_ctrl_wheel = false;
        let mut zoomed = false;
        for ev in events {
            match ev {
                egui::Event::MouseWheel { unit, delta, modifiers, .. } => {
                    let ctrl = modifiers.ctrl || modifiers.command;
                    if ctrl {
                        had_ctrl_wheel = true;
                    }
                    if crate::markup_touch::is_swipe(&mut self.wheel_pad, *delta, *unit, ctrl, time) {
                        // D7.56: two fingers pan (the sheet follows them): view.panBy(-e.deltaX, -e.deltaY)
                        self.pan += *delta;
                        continue;
                    }
                    let f = crate::markup_touch::wheel_zoom(delta.y, *unit, ctrl, 1.0);
                    zoom_about(&mut self.pan, &mut self.zoom, at, f);
                    zoomed = true;
                }
                egui::Event::Zoom(f) => {
                    // a platform pinch gesture (macOS's Trackpad pinch; elsewhere a ctrl wheel arrives as a wheel)
                    if !had_ctrl_wheel {
                        zoom_about(&mut self.pan, &mut self.zoom, at, f64::from(*f));
                        zoomed = true;
                    }
                }
                _ => {}
            }
        }
        if zoomed {
            self.tools.px = 1.0 / self.zoom;
            self.takeoff.px = 1.0 / self.zoom;
        }
    }

    fn size(&self) -> (f64, f64) {
        self.cur.pages.get(self.page).map_or((612.0, 792.0), |p| (p.width, p.height))
    }

    /// Go to a page (0-based) and fit it.
    pub fn go(&mut self, i: usize) {
        if i < self.cur.pages.len() && i != self.page {
            self.page = i;
            self.fitted = false;
        }
    }

    /// Fit the page in the view on the next frame.
    pub fn fit(&mut self) {
        self.fitted = false;
    }

    /// `view.fit('width')` (viewer.js): the page across the view with the 16 px padding at the sides and the top,
    /// the height left to scroll.
    pub fn fit_width(&mut self) {
        let Some(view) = self.view_size else {
            self.fit();
            return;
        };
        let (w, _) = self.size();
        let z = ((f64::from(view.x) - 32.0) / w).clamp(ZOOM_MIN, ZOOM_MAX);
        self.zoom = z;
        let sw = w * z;
        self.pan = Vec2::new(((f64::from(view.x) - sw) / 2.0) as f32, 16.0);
        self.fitted = true;
    }

    fn fit_to(&mut self, view: Vec2) {
        let (w, h) = self.size();
        let z = (f64::from(view.x) / w).min(f64::from(view.y) / h) * 0.95;
        self.zoom = z.clamp(ZOOM_MIN, ZOOM_MAX);
        let (sw, sh) = (w * self.zoom, h * self.zoom);
        self.pan = Vec2::new(((f64::from(view.x) - sw) / 2.0) as f32, ((f64::from(view.y) - sh) / 2.0) as f32);
        self.fitted = true;
    }

    /// Render the page at `scale` into the texture.
    fn render(&mut self, ctx: &egui::Context, scale: f64) {
        let t0 = web_time::Instant::now();
        let own = self.show_markups && self.cur.annots_drawn.get(self.page).copied().unwrap_or(false);
        let doc = self.cur.base_doc.as_ref().unwrap_or(&self.cur.doc);
        match pdfread::render_rgba(doc, self.page, scale, !own) {
            Ok((mut rgba, w, h)) => {
                if self.tools.contrast != "normal" {
                    apply_page_contrast(&mut rgba, &self.tools.contrast);
                }
                let img = egui::ColorImage::from_rgba_premultiplied([w, h], &rgba);
                let opts = egui::TextureOptions::LINEAR;
                match &mut self.tex {
                    Some((t, _, _)) => t.set(img, opts),
                    None => self.tex = Some((ctx.load_texture("pdf-page", img, opts), self.page, scale)),
                }
                if let Some(t) = &mut self.tex {
                    t.1 = self.page;
                    t.2 = scale;
                }
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
        self.render_ms = t0.elapsed().as_secs_f64() * 1000.0;
    }

    /// The sheet list (page labels), with each page's paper size and the "By size" grouping (pagesize.js, 0.11).
    pub fn sheets(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        if self.mode == "takeoff" {
            self.sheets_takeoff(ui, t);
            return;
        }
        if !self.store.markups.is_empty() {
            let label = format!("{} ({} / {})", t0("tab.list"), self.page_markups(), self.store.markups.len());
            if ui.checkbox(&mut self.show_markups, egui::RichText::new(label).color(t.text)).changed() {
                // the page is drawn with or without its annotations' own appearances
                self.tex = None;
            }
            ui.separator();
        }
        let mut by = self.by_size;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut by, egui::RichText::new(t0("psize.by")).small()).on_hover_text(t0("psize.by.title"));
        });
        self.by_size = by;
        let mut go_to: Option<(String, usize)> = None;
        let several = !self.others.is_empty();
        let cur_id = self.cur.id.clone();
        let cur_page = self.page;
        // the rows are gathered first (the UI closure borrows no PdfFile)
        type Row = (String, String, usize, String, cc_markup::pagesize::PageSize);
        let mut files_meta: Vec<(String, String)> = Vec::new();
        let mut rows: Vec<Row> = Vec::new();
        {
            let files = self.files();
            for f in &files {
                files_meta.push((f.id.clone(), f.name.clone()));
                for i in 0..f.pages.len() {
                    let label = f.title(&self.store, i);
                    let key = f.page_keys.get(i).cloned().unwrap_or_default();
                    let z = page_size_of(&f.pages[i]);
                    rows.push((f.id.clone(), key, i, label, z));
                }
            }
        }
        let by = self.by_size;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let render_row = |ui: &mut egui::Ui, r: &Row, go_to: &mut Option<(String, usize)>| {
                let on = r.0 == cur_id && r.2 == cur_page;
                if ui.selectable_label(on, egui::RichText::new(&r.3).color(t.text)).clicked() {
                    *go_to = Some((r.0.clone(), r.2));
                }
                let name = r.4.name.map_or_else(|| t0("psize.custom"), str::to_string);
                let txt = cc_markup::pagesize::size_text(&r.4);
                let short = txt.split(" (").next().unwrap_or(&txt).to_string();
                let orient = cc_markup::i18n::t(&format!("psize.orient.{}", r.4.orient), &[]);
                ui.label(egui::RichText::new(format!("{name} · {short} · {orient}")).small().color(t.text_dim));
            };
            if by {
                let items: Vec<(String, Option<cc_markup::pagesize::PageSize>)> =
                    rows.iter().map(|r| (r.1.clone(), Some(r.4.clone()))).collect();
                for g in cc_markup::pagesize::group_by_size(&items) {
                    let n = g.keys.len();
                    let gz = cc_markup::pagesize::PageSize {
                        w_mm: g.w_mm,
                        h_mm: g.h_mm,
                        w_in: g.w_mm / cc_markup::pagesize::IN,
                        h_in: g.h_mm / cc_markup::pagesize::IN,
                        ..Default::default()
                    };
                    let txt = cc_markup::pagesize::size_text(&gz);
                    let short = txt.split(" (").next().unwrap_or(&txt).to_string();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(g.name.unwrap_or(&t0("psize.custom")))
                                .strong()
                                .family(crate::theme::bold_family())
                                .color(t.text),
                        );
                        ui.label(egui::RichText::new(short).small().color(t.text_dim));
                        ui.label(
                            egui::RichText::new(cc_markup::i18n::t("psize.group.n", &[("n", cc_markup::i18n::Fill::N(n as f64))]))
                                .small()
                                .color(t.text_dim),
                        );
                        if g.odd {
                            ui.label(egui::RichText::new(t0("psize.odd")).small().color(t.accent));
                        }
                    });
                    for key in &g.keys {
                        for r in rows.iter().filter(|r| &r.1 == key) {
                            render_row(ui, r, &mut go_to);
                        }
                    }
                }
            } else {
                for f in &files_meta {
                    if several {
                        ui.label(egui::RichText::new(&f.1).small().strong().family(crate::theme::bold_family()).color(t.text_dim));
                    }
                    for r in rows.iter().filter(|r| &r.0 == &f.0) {
                        render_row(ui, r, &mut go_to);
                    }
                }
            }
        });
        if let Some((id, i)) = go_to {
            self.go_file(&id, i);
        }
    }

    /// TakeoffCraft's sheet list: every row has the page's paper size (pagesize.js), and "By size" groups the set.
    fn sheets_takeoff(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        if !self.store.markups.is_empty() {
            let label = format!("{} ({} / {})", t0("tab.list"), self.page_markups(), self.store.markups.len());
            if ui.checkbox(&mut self.show_markups, egui::RichText::new(label).color(t.text)).changed() {
                self.tex = None;
            }
            ui.separator();
        }
        let mut by = self.by_size;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut by, egui::RichText::new(cc_takeoff::i18n::t("psize.by")).small())
                .on_hover_text(cc_takeoff::i18n::t("psize.by.title"));
        });
        self.by_size = by;
        let mut go_to: Option<(String, usize)> = None;
        let several = !self.others.is_empty();
        let cur_id = self.cur.id.clone();
        let cur_page = self.page;
        type Row = (String, String, usize, String, cc_takeoff::pagesize::PageSize);
        let mut files_meta: Vec<(String, String)> = Vec::new();
        let mut rows: Vec<Row> = Vec::new();
        {
            let files = self.files();
            for f in &files {
                files_meta.push((f.id.clone(), f.name.clone()));
                for i in 0..f.pages.len() {
                    let label = f.title(&self.store, i);
                    let key = f.page_keys.get(i).cloned().unwrap_or_default();
                    let z = takeoff_page_size_of(&f.pages[i]);
                    rows.push((f.id.clone(), key, i, label, z));
                }
            }
        }
        let by = self.by_size;
        let tr = |key: &str, vars: &[(&str, String)]| crate::lang::t(&cc_takeoff::i18n::CATALOG, key, vars);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let render_row = |ui: &mut egui::Ui, r: &Row, go_to: &mut Option<(String, usize)>| {
                let on = r.0 == cur_id && r.2 == cur_page;
                if ui.selectable_label(on, egui::RichText::new(&r.3).color(t.text)).clicked() {
                    *go_to = Some((r.0.clone(), r.2));
                }
                let custom = tr("psize.custom", &[]);
                let name = r.4.name.map_or(custom.as_str(), |n| n);
                let txt = cc_takeoff::pagesize::size_text(&r.4);
                let short = txt.split(" (").next().unwrap_or(&txt).to_string();
                ui.label(egui::RichText::new(format!("{name} · {short}")).small().color(t.text_dim));
            };
            if by {
                let items: Vec<(String, Option<cc_takeoff::pagesize::PageSize>)> =
                    rows.iter().map(|r| (r.1.clone(), Some(r.4.clone()))).collect();
                for g in cc_takeoff::pagesize::group_by_size(&items) {
                    let n = g.keys.len();
                    let gz = cc_takeoff::pagesize::PageSize {
                        w_mm: g.w_mm,
                        h_mm: g.h_mm,
                        w_in: g.w_mm / cc_takeoff::pagesize::IN,
                        h_in: g.h_mm / cc_takeoff::pagesize::IN,
                        ..Default::default()
                    };
                    let txt = cc_takeoff::pagesize::size_text(&gz);
                    let short = txt.split(" (").next().unwrap_or(&txt).to_string();
                    ui.horizontal_wrapped(|ui| {
                        let custom = tr("psize.custom", &[]);
                        ui.label(
                            egui::RichText::new(g.name.unwrap_or(custom.as_str()))
                                .strong()
                                .family(crate::theme::bold_family())
                                .color(t.text),
                        );
                        ui.label(egui::RichText::new(short).small().color(t.text_dim));
                        ui.label(egui::RichText::new(tr("psize.group.n", &[("n", n.to_string())])).small().color(t.text_dim));
                        if g.odd {
                            ui.label(egui::RichText::new(tr("psize.odd", &[])).small().color(t.accent));
                        }
                    });
                    for key in &g.keys {
                        for r in rows.iter().filter(|r| &r.1 == key) {
                            render_row(ui, r, &mut go_to);
                        }
                    }
                }
            } else {
                for f in &files_meta {
                    if several {
                        ui.label(egui::RichText::new(&f.1).small().strong().family(crate::theme::bold_family()).color(t.text_dim));
                    }
                    for r in rows.iter().filter(|r| &r.0 == &f.0) {
                        render_row(ui, r, &mut go_to);
                    }
                }
            }
        });
        if let Some((id, i)) = go_to {
            self.go_file(&id, i);
        }
    }

    /// The sheet list with the Spaces under it.
    pub fn sheets_and_spaces(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        if self.mode != "takeoff" {
            // MarkupCraft's left panel (ui.inc): Find text, Bookmarks and Spaces as folding rows, then the Sheets
            self.find_panels(ui, t);
            self.batch_panel(ui, t);
            self.issues_panel(ui, t);
            crate::shell::fold_row(
                ui,
                t,
                "mc-spaces-row",
                "bounding-box-circles",
                &cc_markup::i18n::t0("space.h"),
                &cc_markup::i18n::t0("space.h.title"),
                None,
                |ui| self.spaces_list(ui, t),
            );
            // layers-ui.js: the Layers row, then the Sheets head
            self.layers_panel(ui, t);
            ui.add_space(12.0);
            crate::shell::h_plain(ui, t, &cc_markup::i18n::t0("sheets.h"));
            self.sheets(ui, t);
            return;
        }
        // TakeoffCraft's ui.inc: the Sheets head over the list
        crate::shell::h(ui, t, &cc_takeoff::i18n::t("sheets.h"));
        let h = ui.available_height();
        ui.allocate_ui(egui::vec2(ui.available_width(), (h * 0.62).max(80.0)), |ui| self.sheets(ui, t));
        crate::shell::sec_break(ui, t);
        egui::ScrollArea::vertical().id_salt("mc-spaces").auto_shrink([false, false]).show(ui, |ui| self.spaces_panel(ui, t));
    }

    /// The page in `rect`: drag pans (any button), the wheel zooms about the pointer, Page Up / Down turn pages.
    pub fn show(&mut self, ui: &mut egui::Ui, rect: Rect, t: &Tokens) {
        if self.mode == "takeoff" && self.d3.is_some() {
            self.sync_takeoff();
            self.show3d(ui, rect, t);
            return;
        }
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        ui.painter().rect_filled(rect, 0.0, t.canvas_bg);
        if !self.fitted {
            self.fit_to(rect.size());
        }
        self.view_size = Some(rect.size());
        // Touch on the MarkupCraft sheet (`pointer-ui.js`, MRK-012) and its wheel: the pinch, deferred tap and long
        // press run here; the pointer handling below skips what the touch path consumed (`stopImmediatePropagation`).
        let mut touch = crate::markup_touch::Consumed::default();
        if self.mode != "takeoff" {
            let (events, time, shift) = ui.input(|i| {
                let ev: Vec<egui::Event> = i
                    .events
                    .iter()
                    .filter(|e| {
                        matches!(
                            e,
                            egui::Event::Touch { .. }
                                | egui::Event::PointerButton { pressed: true, .. }
                                | egui::Event::MouseWheel { .. }
                                | egui::Event::Zoom(_)
                        )
                    })
                    .cloned()
                    .collect();
                (ev, i.time, i.modifiers.shift)
            });
            touch = self.touch_frame(ui.ctx(), &events, time, shift, rect);
            self.wheel_frame(ui.input(|i| i.pointer.hover_pos()), rect, &events, time);
        }
        let origin = rect.min + self.pan;
        // pointer-ui.js pointermove: a finger has no pointer to show (null while it is down)
        self.pointer = if self.touch.busy() { None } else { resp.hover_pos().map(|p| self.to_pdf(origin, p)) };
        self.poll_autocount(ui.ctx());
        self.areacopy.dpr = f64::from(ui.ctx().pixels_per_point());
        self.poll_countall();
        if self.takeoff.ca_job_active() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
        if std::mem::take(&mut self.takeoff.ca_start) && self.mode == "takeoff" {
            self.start_countall(true);
        }
        if self.mode == "takeoff" && self.ca_busy() {
            if resp.dragged() {
                self.pan += resp.drag_delta();
            }
        } else if self.mode == "takeoff" && self.autocount_busy() {
            if resp.dragged() {
                self.pan += resp.drag_delta();
            }
        } else if self.mode == "takeoff" && self.takeoff.ac_tool && self.takeoff.ac.is_none() {
            // Auto count: a primary drag boxes the symbol, release searches this sheet
            let key = self.takeoff.sheet(self.page);
            if resp.drag_started_by(egui::PointerButton::Primary)
                && let Some(p) = ui.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos())
            {
                let q = self.to_pdf(origin, p);
                self.takeoff.ac_box = Some((q, q));
            } else if resp.dragged_by(egui::PointerButton::Primary)
                && let (Some(p), Some((a, _))) = (resp.interact_pointer_pos(), self.takeoff.ac_box)
            {
                self.takeoff.ac_box = Some((a, self.to_pdf(origin, p)));
            } else if resp.drag_stopped()
                && let Some((a, b)) = self.takeoff.ac_box.take()
            {
                self.run_autocount(&key, a, b, true);
            } else if resp.dragged() {
                self.pan += resp.drag_delta();
            }
        } else if self.mode == "takeoff" && self.takeoff.ac.is_some() {
            // the review: a click rejects or restores a match, Enter adds them, Esc discards
            if resp.dragged() {
                self.pan += resp.drag_delta();
            } else if resp.clicked()
                && let Some(p) = resp.interact_pointer_pos()
            {
                let q = self.to_pdf(origin, p);
                let key = self.takeoff.sheet(self.page);
                if let Some(ac) = self.takeoff.ac.as_mut() {
                    ac.toggle(&key, q);
                }
            }
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.takeoff.accept_autocount();
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.takeoff.ac = None;
            }
        } else if self.mode == "takeoff" && self.takeoff.ca.as_ref().is_some_and(|c| c.phase == crate::countall_ui::Phase::Results) {
            // Count everything's review: a click turns a find off (or on again), Esc closes the session
            if resp.dragged() {
                self.pan += resp.drag_delta();
            } else if resp.clicked()
                && let Some(p) = resp.interact_pointer_pos()
            {
                let q = self.to_pdf(origin, p);
                let key = self.takeoff.sheet(self.page);
                if let Some(ca) = self.takeoff.ca.as_mut() {
                    ca.toggle_at(&key, q);
                }
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.takeoff.ca_stop();
            }
        } else if self.mode == "takeoff" && self.takeoff.ca_tool && self.takeoff.ca.is_none() {
            // Count everything: a primary drag boxes the legend, release reads it on this sheet
            let key = self.takeoff.sheet(self.page);
            if resp.drag_started_by(egui::PointerButton::Primary)
                && let Some(p) = ui.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos())
            {
                let q = self.to_pdf(origin, p);
                self.takeoff.ca_box = Some((q, q));
            } else if resp.dragged_by(egui::PointerButton::Primary)
                && let (Some(p), Some((a, _))) = (resp.interact_pointer_pos(), self.takeoff.ca_box)
            {
                self.takeoff.ca_box = Some((a, self.to_pdf(origin, p)));
            } else if resp.drag_stopped()
                && let Some((a, b)) = self.takeoff.ca_box.take()
            {
                let _ = self.countall_read_box(&key, a, b);
            } else if resp.dragged() {
                self.pan += resp.drag_delta();
            }
        } else if self.mode == "takeoff" && self.takeoff.ca.is_some() {
            // the legend's symbols (review) or a run under way: pan only, the panel drives the rest
            if resp.dragged() {
                self.pan += resp.drag_delta();
            }
        } else if self.mode == "takeoff" {
            self.sync_takeoff();
            let key = self.takeoff.cur_sheet.clone();
            let shift = ui.input(|i| i.modifiers.shift);
            // pointFor: the pointer lands on the drawing's linework (Snap) or 45° from the last point
            // (pointerleave clears it; with no pointer at all — scripts — what a command set stays)
            if let Some(p) = resp.hover_pos() {
                let raw = self.to_pdf(origin, p);
                self.takeoff.cursor = Some(self.tk_point_for(raw, shift));
            } else if ui.input(|i| i.pointer.has_pointer()) {
                self.takeoff.cursor = None;
                self.takeoff.snap.hit = None;
            }
            crate::takeoffsnap::keys(self, ui);
            // the Path tool's hover (pick-ui.js pickHover): the paths of the sheet's own linework under the pointer
            if self.takeoff.tool == "path"
                && let Some(c) = self.takeoff.cursor
                && let Some(ix) = self.tk_snap_idx()
            {
                let tol = 8.0 / self.zoom;
                self.takeoff.path_ix = Some(ix.clone());
                self.takeoff.path_shift = shift;
                self.takeoff.path_hover(&ix, cc_takeoff::geom::P::new(c[0], c[1]), tol);
            }
            if self.takeoff.tool == "cadgeom" {
                // 0.7 TD.4: a click picks / unpicks the object under it; a drag boxes a window of objects
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(o) = ui.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos()) {
                        let q = self.to_pdf(origin, o);
                        self.takeoff.geom_box = Some((q, q));
                    }
                } else if resp.dragged_by(egui::PointerButton::Primary) {
                    if let (Some(p), Some((a, _))) = (resp.interact_pointer_pos(), self.takeoff.geom_box) {
                        self.takeoff.geom_box = Some((a, self.to_pdf(origin, p)));
                    }
                } else if resp.drag_stopped() {
                    if let Some((a, b)) = self.takeoff.geom_box.take() {
                        let dx = (a[0] - b[0]) * self.zoom;
                        let dy = (a[1] - b[1]) * self.zoom;
                        if dx.hypot(dy) > 6.0 {
                            self.takeoff.geom_window(&key, a, b, shift);
                        } else {
                            self.takeoff.click_mod(&key, a, shift);
                        }
                    }
                } else if resp.clicked()
                    && let Some(p) = resp.interact_pointer_pos()
                {
                    let raw = self.to_pdf(origin, p);
                    let q = self.tk_point_for(raw, shift);
                    self.takeoff.click_mod(&key, q, shift);
                } else if resp.secondary_clicked() {
                    self.takeoff.set_tool("select");
                }
            } else {
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    // a corner (or an arc's middle) of the selected mark is grabbed where the press began
                    let at = ui.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos());
                    self.takeoff.drag = match at {
                        Some(o) if self.takeoff.tool == "select" && self.takeoff.paste.is_none() => {
                            self.takeoff.handle_at(&key, self.to_pdf(origin, o))
                        }
                        _ => None,
                    };
                }
                if self.takeoff.drag.is_some() && resp.dragged_by(egui::PointerButton::Primary) {
                    if let Some(p) = resp.interact_pointer_pos() {
                        let raw = self.to_pdf(origin, p);
                        let q = self.tk_point_for(raw, shift);
                        self.takeoff.drag_to(q);
                    }
                } else if resp.dragged() {
                    self.pan += resp.drag_delta();
                }
                if resp.drag_stopped() && self.takeoff.drag.is_some() {
                    self.takeoff.commit_drag();
                } else if resp.double_clicked() {
                    if self.takeoff.mid.is_none() {
                        self.takeoff.finish(&key);
                    }
                } else if resp.clicked()
                    && let Some(p) = resp.interact_pointer_pos()
                {
                    let raw = self.to_pdf(origin, p);
                    let q = self.tk_point_for(raw, shift);
                    if self.takeoff.tool == "path" {
                        match self.tk_snap_idx() {
                            Some(ix) => {
                                let tol = 8.0 / self.zoom;
                                self.takeoff.path_ix = Some(ix.clone());
                                self.takeoff.path_shift = shift;
                                self.takeoff.path_click(&ix, &key, cc_takeoff::geom::P::new(q[0], q[1]), tol, shift);
                            }
                            None => self.takeoff.message = cc_takeoff::i18n::t("sx.su880.nolines"),
                        }
                    } else {
                        self.takeoff.click_mod(&key, q, shift);
                    }
                } else if resp.secondary_clicked() {
                    self.takeoff.finish(&key);
                }
            }
            if !ui.ctx().egui_wants_keyboard_input() && self.takeoff.snap.typein.is_none() {
                let (enter, esc, tab, bracket_open, bracket_close, e, r) = ui.input(|i| {
                    let plain = !i.modifiers.command && !i.modifiers.alt;
                    (
                        i.key_pressed(egui::Key::Enter),
                        i.key_pressed(egui::Key::Escape),
                        i.key_pressed(egui::Key::Tab),
                        i.key_pressed(egui::Key::OpenBracket),
                        i.key_pressed(egui::Key::CloseBracket),
                        plain && i.key_pressed(egui::Key::E),
                        plain && i.key_pressed(egui::Key::R),
                    )
                });
                // the Path tool's keys (pick-ui.js pickKey): Tab cycles, [ ] step the tolerance, Enter adds, Esc clears
                if self.takeoff.tool == "path" {
                    if tab {
                        self.takeoff.path_cycle();
                    }
                    if (bracket_open || bracket_close)
                        && let Some(ix) = self.tk_snap_idx()
                    {
                        self.takeoff.path_step_gap(&ix, if bracket_close { 1.0 } else { -1.0 });
                    }
                    if enter && !self.takeoff.path.staged.is_empty() {
                        if let Some(ix) = self.tk_snap_idx() {
                            match self.takeoff.path_commit(&key, &ix) {
                                Ok(n) if n > 0 => {
                                    self.takeoff.message =
                                        cc_takeoff::i18n::tf("sx.su880.added", &[("n", cc_takeoff::i18n::F::N(n as f64))]);
                                }
                                Ok(_) => {}
                                Err(e) => self.takeoff.message = e,
                            }
                        }
                    }
                }
                if enter && !self.takeoff.pts.is_empty() {
                    self.takeoff.finish(&key);
                }
                if enter && self.takeoff.tool == "cadgeom" {
                    self.takeoff.add_geometry(&key);
                }
                if esc {
                    if self.takeoff.tool == "path" && !self.takeoff.path.staged.is_empty() {
                        self.takeoff.path_clear();
                    } else {
                        self.takeoff.escape();
                    }
                }
                if e {
                    let d = !self.takeoff.deduct;
                    self.takeoff.toggle_deduct(d);
                }
                if r {
                    let a = !self.takeoff.arc;
                    self.takeoff.toggle_arc(a);
                }
            }
        }
        self.base_sync();
        self.area_sync();
        let pan_drag = self.mode != "takeoff"
            && !(touch.press || touch.release || touch.mov)
            && (resp.dragged_by(egui::PointerButton::Middle)
                || resp.dragged_by(egui::PointerButton::Secondary)
                || (resp.dragged_by(egui::PointerButton::Primary) && self.tools.tool == "pan"));
        self.tools.px = 1.0 / self.zoom;
        self.tools.rot = self.page_rot();
        self.takeoff.px = 1.0 / self.zoom;
        if self.mode == "takeoff" {
        } else if pan_drag {
            self.pan += resp.drag_delta();
        } else if self.tools.tool != "pan" {
            // the tools take raw pointer events, as markupcraft.js's pointerdown / move / up / dblclick
            let (pressed, released, pos, shift, time) = ui
                .input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.latest_pos(), i.modifiers.shift, i.time));
            // what the touch path consumed this frame is not the mouse's (a deferred tap's press, a pinch's moves)
            let (pressed, released) = (pressed && !touch.press, released && !touch.release);
            let moving = !touch.mov && !touch.press && !touch.release;
            if self.tools.tool == "areacopy" {
                // areacopy-ui.js: down / move / up take screen pixels from the page's top-left
                if let Some(pos) = pos {
                    let s = [f64::from(pos.x - origin.x), f64::from(pos.y - origin.y)];
                    let mut went_down = false;
                    if pressed && resp.hovered() {
                        self.area_down(s);
                        went_down = true;
                    }
                    if released && (!(pressed && resp.hovered()) || went_down) {
                        self.area_up(s);
                    } else if moving && (resp.hovered() || self.areacopy.dragging()) {
                        self.area_move(s);
                    }
                }
            } else if let Some(pos) = pos {
                let s = [f64::from(pos.x - origin.x), f64::from(pos.y - origin.y)];
                let q = self.to_pdf(origin, pos);
                let ctrl = ui.input(|i| i.modifiers.command);
                let link_hit = (pressed && resp.hovered() && ctrl && self.tools.tool == "select")
                    .then(|| {
                        let key = self.sheet_key();
                        let list: Vec<&cc_markup::model::Markup> =
                            self.store.every_on(&key).into_iter().filter(|m| self.store.open(m)).collect();
                        cc_markup::geom::pick(&list, q, self.tools.tolerance(), &|m| self.env_of(m))
                            .filter(|m| !m.link.is_empty())
                            .map(|m| m.id.clone())
                    })
                    .flatten();
                let mut went_down = false;
                if let Some(id) = link_hit {
                    let _ = self.follow_link(&id);
                } else if pressed && resp.hovered() {
                    let dbl = self.last_press.is_some_and(|(t0, s0)| time - t0 < 0.4 && (s0[0] - s[0]).hypot(s0[1] - s[1]) < 5.0);
                    self.last_press = Some((time, s));
                    self.gesture_down(q, s, shift, dbl);
                    went_down = true;
                }
                if released && (!(pressed && resp.hovered()) || went_down) {
                    self.gesture_up(q, s, shift);
                } else if moving && !pressed && !released && (resp.hovered() || self.tools.busy()) {
                    if self.tools.tool == "content" {
                        self.base_move(q, s, shift);
                    } else {
                        self.tools.mv(&self.store, q, s, shift);
                    }
                }
            }
        }
        if self.mode != "takeoff" {
            self.arc_typing(ui, origin);
        }
        if self.mode != "takeoff" && !ui.ctx().egui_wants_keyboard_input() {
            if ui.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft)) && !self.back_stack.is_empty() {
                self.go_back();
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                if self.tools.tool == "areacopy" {
                    if !self.area_key_escape() {
                        self.tools.cancel();
                    }
                } else if self.tools.tool == "content" {
                    self.base_key_escape();
                } else {
                    self.tools.cancel();
                }
                if self.cmp.aligning.take().is_some() {
                    self.cmp.pic = None;
                }
            }
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if self.tools.tool == "areacopy" {
                    if self.areacopy.area.is_some() {
                        self.area_copy(false);
                    }
                } else if self.tools.tool == "content" {
                    self.base_key_enter();
                } else {
                    let key = self.sheet_key();
                    self.tools.enter(&mut self.store, &key);
                }
            }
        }
        let typing = ui.ctx().egui_wants_keyboard_input();
        let arc_back = !typing && self.mode != "takeoff" && self.tools.arc_started() && ui.input(|i| i.key_pressed(egui::Key::Backspace));
        if arc_back {
            self.tools.arc_back();
        }
        if !typing && !arc_back && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
            if self.mode == "takeoff" {
                if self.takeoff.tool == "path" && !self.takeoff.path.staged.is_empty() {
                    if let Some(ix) = self.tk_snap_idx() {
                        self.takeoff.path_trim(&ix);
                    }
                } else if self.takeoff.mid.is_some() || !self.takeoff.pts.is_empty() {
                    self.takeoff.drop_last_point();
                } else {
                    let _ = self.takeoff.edit(&self.takeoff.cur_sheet.clone(), "delete");
                }
            } else if self.tools.tool == "content" {
                self.base_key_delete();
            } else {
                self.tools.delete_selected(&mut self.store);
            }
        }
        // Arrow keys move the Content tool's selection (1 px, 10 with Shift)
        if !typing && self.mode != "takeoff" && self.tools.tool == "content" {
            let (l, r, u, d, shift) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowLeft),
                    i.key_pressed(egui::Key::ArrowRight),
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                    i.modifiers.shift,
                )
            });
            let step = if shift { 10.0 } else { 1.0 };
            if l || r || u || d {
                let dx = if l {
                    -step
                } else if r {
                    step
                } else {
                    0.0
                };
                let dy = if u {
                    -step
                } else if d {
                    step
                } else {
                    0.0
                };
                self.base_key_nudge(dx, dy);
            }
        }
        if !typing && ui.input(|i| i.modifiers.command && (i.key_pressed(egui::Key::Z) || i.key_pressed(egui::Key::Y))) {
            let redo = ui.input(|i| i.modifiers.shift || i.key_pressed(egui::Key::Y));
            // the Path tool's undo per segment (keys-ui.js: Ctrl+Z with picked segments trims the last one)
            if self.mode == "takeoff" && !redo && self.takeoff.tool == "path" && !self.takeoff.path.staged.is_empty() {
                if let Some(ix) = self.tk_snap_idx() {
                    self.takeoff.path_trim(&ix);
                }
            } else if self.mode == "takeoff" {
                self.takeoff.history(redo);
            } else {
                self.history(redo);
            }
        }
        if !typing && self.mode == "takeoff" {
            // Ctrl+C / X / V (Ctrl+Shift+V in place), Ctrl+D, Ctrl+A, as takeoffcraft.js's keydown
            let (copy, cut, paste, shift, dup, all) = ui.input(|i| {
                let ev = |f: &dyn Fn(&egui::Event) -> bool| i.events.iter().any(f);
                (
                    ev(&|e| matches!(e, egui::Event::Copy)),
                    ev(&|e| matches!(e, egui::Event::Cut)),
                    ev(&|e| matches!(e, egui::Event::Paste(_))),
                    i.modifiers.shift,
                    i.modifiers.command && i.key_pressed(egui::Key::D),
                    i.modifiers.command && i.key_pressed(egui::Key::A),
                )
            });
            let key = self.takeoff.cur_sheet.clone();
            for (on, what) in [
                (copy, "copy"),
                (cut, "cut"),
                (paste && shift, "paste-in-place"),
                (paste && !shift, "paste"),
                (dup, "duplicate"),
                (all, "select-all"),
            ] {
                if on {
                    let _ = self.takeoff.edit(&key, what);
                }
            }
        }
        // the single-key tool shortcuts (keys-ui.js): v select, l linear, a area, o circle, x cut-out, c count,
        // s auto count — no modifier, not typing, no open type-in
        if !typing && self.mode == "takeoff" && self.takeoff.snap.typein.is_none() && !ui.input(|i| i.modifiers.command || i.modifiers.alt)
        {
            let key = ui.input(|i| {
                for (k, n) in [
                    (egui::Key::V, "v"),
                    (egui::Key::L, "l"),
                    (egui::Key::A, "a"),
                    (egui::Key::O, "o"),
                    (egui::Key::P, "p"),
                    (egui::Key::X, "x"),
                    (egui::Key::C, "c"),
                    (egui::Key::S, "s"),
                ] {
                    if i.key_pressed(k) {
                        return Some(n);
                    }
                }
                None
            });
            if let Some(tool) = key.and_then(cc_takeoff::keys_ui::tool_key) {
                match tool {
                    "select" => {
                        self.takeoff.set_tool("select");
                    }
                    "linear" | "area" | "count" => {
                        if self.takeoff.ensure_kind(tool) {
                            self.takeoff.set_tool("draw");
                        }
                    }
                    "circle" => {
                        self.takeoff.set_tool("circle");
                    }
                    "path" => {
                        self.takeoff.set_tool("path");
                    }
                    "cutout" => {
                        self.takeoff.set_tool("cutout");
                    }
                    "autocount" => {
                        if self.takeoff.ensure_kind("count") {
                            self.takeoff.ac_tool = true;
                        }
                    }
                    _ => {}
                }
            }
            // f fits the page, +/=/- zoom about the view's centre, 3 toggles the 3D check view (keys-ui.js)
            let (f, w, plus, minus, three) = ui.input(|i| {
                // keys-ui.js reaches these only when no command/meta and no Alt is held (Ctrl+F, Alt+3 do nothing)
                let plain = !i.modifiers.command && !i.modifiers.alt;
                (
                    plain && i.key_pressed(egui::Key::F),
                    plain && i.key_pressed(egui::Key::W),
                    plain && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals)),
                    plain && i.key_pressed(egui::Key::Minus),
                    plain && i.key_pressed(egui::Key::Num3),
                )
            });
            if f {
                self.fit();
            }
            if w {
                self.fit_width();
            }
            if plus || minus {
                let factor = if plus { 1.25 } else { 0.8 };
                let nz = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
                let k = (nz / self.zoom) as f32;
                if let Some(vs) = self.view_size {
                    let at = vs / 2.0;
                    self.pan = at - (at - self.pan) * k;
                }
                self.zoom = nz;
            }
            if three {
                let on = self.d3.is_none();
                self.toggle3d(on);
            }
        }
        if !typing && self.mode != "takeoff" {
            // Ctrl+C / X / V (egui hands them over as events), Ctrl+Shift+V pastes in place, Ctrl+D duplicates, Ctrl+A
            let (copy, cut, paste, shift, dup, all) = ui.input(|i| {
                let ev = |f: &dyn Fn(&egui::Event) -> bool| i.events.iter().any(f);
                (
                    ev(&|e| matches!(e, egui::Event::Copy)),
                    ev(&|e| matches!(e, egui::Event::Cut)),
                    ev(&|e| matches!(e, egui::Event::Paste(_))),
                    i.modifiers.shift,
                    i.modifiers.command && i.key_pressed(egui::Key::D),
                    i.modifiers.command && i.key_pressed(egui::Key::A),
                )
            });
            // the Content tool has its own selection (base-ui.js key): copy / cut / duplicate page content
            let content = self.tools.tool == "content";
            let areacopy = self.tools.tool == "areacopy";
            let has = if content { !self.baseui.sel.is_empty() } else { !self.tools.sel.is_empty() };
            if copy && areacopy {
                self.area_copy(false);
            } else if copy && has {
                if content {
                    self.content_copy("copy");
                } else {
                    self.copy("copy");
                }
            }
            if cut && has {
                if content {
                    self.content_copy("cut");
                } else {
                    self.cut();
                }
            }
            if paste {
                // page content copied last pastes as page content (clipboard-ui.js paste chooses the newer clip)
                let at = if self.tools.paste_at == "pointer" { self.pointer } else { None };
                if shift {
                    self.paste("place", None);
                } else {
                    self.paste(if at.is_some() { "pointer" } else { "offset" }, at);
                }
            }
            if dup && has {
                if content {
                    self.content_duplicate();
                } else {
                    self.duplicate();
                }
            }
            if all {
                if content {
                    self.base_key_select_all();
                } else {
                    self.select_all();
                }
            }
        }
        // the single-letter tool shortcuts (keys-ui.js `ctx.KEYS`, cc_markup::toolkeys): b = Content, v = Select, ...
        if !typing && self.mode != "takeoff" && !ui.input(|i| i.modifiers.command || i.modifiers.alt) {
            let keys: Vec<(egui::Key, bool)> = ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } if !modifiers.command && !modifiers.alt => {
                            Some((*key, modifiers.shift))
                        }
                        _ => None,
                    })
                    .collect()
            });
            for (key, shift) in keys {
                let name = format!("{key:?}");
                let Some(ch) = name.chars().next().filter(|c| c.is_ascii_alphabetic()) else { continue };
                let lk = ch.to_ascii_lowercase().to_string();
                if shift && lk == "c" {
                    let sk = self.sheet_key();
                    self.tools.set_tool(&mut self.store, &sk, "cloud");
                    continue;
                }
                if shift && lk == "h" {
                    // Shift+H: the Show notes switch (`keys-ui.js` / input-markupcraft.js view.notes-toggle)
                    self.notes_toggle(None);
                    continue;
                }
                if let Some(tool) = cc_markup::toolkeys::tool_for_key(&lk).filter(|t| crate::markuptools::TOOLS.contains(t)) {
                    let sk = self.sheet_key();
                    self.tools.set_tool(&mut self.store, &sk, tool);
                }
            }
        }
        if self.mode == "takeoff"
            && let Some(p) = resp.hover_pos()
        {
            let (scroll, zoom_delta) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let f = f64::from(zoom_delta) * (f64::from(scroll) / 400.0).exp();
            if (f - 1.0).abs() > 1e-6 {
                let nz = (self.zoom * f).clamp(ZOOM_MIN, ZOOM_MAX);
                let k = (nz / self.zoom) as f32;
                let at = p - rect.min;
                self.pan = at - (at - self.pan) * k;
                self.zoom = nz;
            }
        }
        let (prev, next) = ui.input(|i| (i.key_pressed(egui::Key::PageUp), i.key_pressed(egui::Key::PageDown)));
        if prev && self.page > 0 {
            self.go(self.page - 1);
        }
        if next {
            self.go(self.page + 1);
        }
        let (w, h) = self.size();
        let ppp = f64::from(ui.ctx().pixels_per_point());
        let want = render_scale(self.zoom * ppp, w, h);
        let stale = self.tex.as_ref().is_none_or(|(_, pg, s)| *pg != self.page || (*s - want).abs() > 1e-9);
        if stale {
            self.render(ui.ctx(), want);
        }
        let page_rect = Rect::from_min_size(rect.min + self.pan, Vec2::new((w * self.zoom) as f32, (h * self.zoom) as f32));
        let painter = ui.painter_at(rect);
        painter.rect_filled(page_rect.expand(1.0), 0.0, Color32::from_gray(90));
        if let Some(tex) = self.compare_picture(ui.ctx(), want) {
            // Compare's picture overlay in place of the page
            painter.image(tex.id(), page_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        } else if let Some((tex, _, _)) = &self.tex {
            painter.image(tex.id(), page_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        if self.mode == "takeoff" {
            self.draw_takeoff_compare(ui.ctx(), &painter, page_rect.min);
        }
        if self.show_markups || crate::markuptools::draws(&self.tools.tool) {
            // picture stamps: their textures first (decoded once, under limits)
            let key = self.sheet_key();
            let srcs: Vec<String> = self.store.every_on(&key).iter().filter(|m| m.kind == "image").map(|m| m.img.clone()).collect();
            for s in srcs {
                self.picture_texture(ui.ctx(), &s);
            }
            self.draw_markups(&painter, page_rect.min);
            if self.mode != "takeoff" {
                self.paint_note_tags(&painter, page_rect.min);
            }
        }
        if self.mode != "takeoff" && self.tools.tool == "content" {
            self.draw_base(&painter, page_rect.min, t);
        }
        if self.mode != "takeoff" && self.tools.tool == "areacopy" {
            self.area_paint(&painter, page_rect.min, t);
        }
        if self.mode != "takeoff" {
            self.draw_field_pins(&painter, page_rect.min);
        }
        if self.mode != "takeoff"
            && let Some(info) = self.cur.pages.get(self.page)
        {
            let (tr, z, o) = (info.transform, self.zoom, page_rect.min);
            let at = move |x: f64, y: f64| {
                let (vx, vy) = pdfread::to_viewport(&tr, x, y);
                o + Vec2::new((vx * z) as f32, (vy * z) as f32)
            };
            self.draw_compare(&painter, &at, ui.visuals().error_fg_color, t.accent);
            self.draw_found(&painter, &at);
        }
        if self.mode != "takeoff" {
            if let Some((a, b)) = self.tools.window() {
                let o = page_rect.min;
                let r = Rect::from_two_pos(o + Vec2::new(a[0] as f32, a[1] as f32), o + Vec2::new(b[0] as f32, b[1] as f32));
                let crossing = b[0] < a[0];
                let c = if crossing { t.accent.gamma_multiply(0.6) } else { t.accent };
                painter.rect_filled(r, 0.0, c.gamma_multiply(0.12));
                painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, c), egui::StrokeKind::Inside);
            }
            self.editor(ui, page_rect.min);
        }
        if let Some(info) = self.cur.pages.get(self.page) {
            let (tr, z, o) = (info.transform, self.zoom, page_rect.min);
            let at = move |x: f64, y: f64| {
                let (vx, vy) = pdfread::to_viewport(&tr, x, y);
                o + Vec2::new((vx * z) as f32, (vy * z) as f32)
            };
            self.takeoff.draw(&painter, &self.takeoff.sheet(self.page), &at);
            if self.mode == "takeoff" {
                self.tk_draw_snap(&painter, &at, t);
            }
        }
        if let Some(e) = &self.error {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, e, egui::FontId::proportional(14.0), t.text);
        }
    }

    /// The text editor over a new or edited text, callout or note (markupcraft.js's textarea): typing grows the box,
    /// Ctrl+Enter or a click on the sheet commits, Esc drops it.
    fn editor(&mut self, ui: &mut egui::Ui, origin: Pos2) {
        let Some(ed) = self.tools.editing.as_ref() else { return };
        let (Some(info), z) = (self.cur.pages.get(self.page), self.zoom) else { return };
        let tr = info.transform;
        let at = |x: f64, y: f64| {
            let (vx, vy) = pdfread::to_viewport(&tr, x, y);
            origin + Vec2::new((vx * z) as f32, (vy * z) as f32)
        };
        let (pos, size) = if ed.m.kind == "note" {
            let p = ed.m.pts().first().copied().unwrap_or([0.0, 0.0]);
            (at(p[0], p[1]) + Vec2::new(26.0, 0.0), Vec2::new(260.0, 110.0))
        } else {
            let r = ed.m.rect.unwrap_or([0.0, 0.0, 100.0, 20.0]);
            let rr = Rect::from_two_pos(at(r[0], r[1]), at(r[2], r[3]));
            (rr.min, Vec2::new(rr.width().max(120.0), rr.height().max(24.0)))
        };
        let mut text = ed.value.clone();
        let mut commit = false;
        let mut cancel = false;
        egui::Area::new(ui.make_persistent_id("mc-editor")).fixed_pos(pos).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            let r = ui.add_sized(
                size,
                egui::TextEdit::multiline(&mut text).hint_text(t0(if ed.m.kind == "note" { "edit.note" } else { "edit.text" })),
            );
            r.request_focus();
            commit = ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.command);
            cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        });
        if text != ed.value {
            self.tools.edit_input(&text);
        }
        let key = self.sheet_key();
        if cancel {
            self.tools.cancel_edit();
        } else if commit {
            self.tick();
            self.tools.commit_edit(&mut self.store, &key);
        }
    }

    /// The markups of this page, drawn from MarkupCraft's display lists (shapes.js: the same list the saved PDF's
    /// appearance streams are made from), PDF user space → the screen through the page's viewport transform.
    fn draw_markups(&self, painter: &egui::Painter, origin: Pos2) {
        use cc_markup::shapes::{Item, ShapeEnv, flatten, place_text, shapes};
        let (Some(key), Some(info)) = (self.cur.page_keys.get(self.page), self.cur.pages.get(self.page)) else { return };
        let tr = info.transform;
        let z = self.zoom;
        let at = |x: f64, y: f64| {
            let (vx, vy) = pdfread::to_viewport(&tr, x, y);
            origin + Vec2::new((vx * z) as f32, (vy * z) as f32)
        };
        let _ = ShapeEnv::default;
        let preview = self.tools.preview(&self.store, key, None);
        let hidden = self.tools.hidden();
        let list: Vec<&cc_markup::model::Markup> = self
            .store
            .every_on(key)
            .into_iter()
            .filter(|m| self.store.shown(m) && m.kind != "foreign" && !hidden.contains(&m.id))
            .chain(preview.iter())
            .collect();
        for m in list {
            // the sheet's scale (dimensions and areas in real units), the count badge, a legend's rows
            let env = self.env_of(m);
            if self.tools.sel.contains(&m.id)
                && let Some(b) = cc_markup::shapes::list_bounds(&shapes(m, &env))
            {
                let r = Rect::from_two_pos(at(b[0], b[1]), at(b[2], b[3])).expand(4.0);
                painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, Color32::from_rgb(0x1f, 0x6f, 0xeb)), egui::StrokeKind::Outside);
            }
            // a sheet link: a small arrow at its top right (screen only)
            if !m.link.is_empty()
                && let Some(b) = cc_markup::geom::bounds_of(m, &env)
            {
                let p = at(b[2], b[3]);
                painter.text(
                    p + Vec2::new(2.0, 2.0),
                    egui::Align2::LEFT_TOP,
                    "\u{2197}",
                    egui::FontId::proportional(11.0),
                    Color32::from_rgb(0x1f, 0x6f, 0xeb),
                );
            }
            for item in shapes(m, &env) {
                match item {
                    Item::Path(p) => {
                        for sub in flatten(&p.d) {
                            let pts: Vec<Pos2> = sub.pts.iter().map(|q| at(q[0], q[1])).collect();
                            if pts.len() < 2 {
                                continue;
                            }
                            if sub.closed
                                && pts.len() >= 3
                                && let Some(f) = p.fill.as_deref().and_then(|c| hex_color(c, p.falpha))
                            {
                                painter.add(egui::Shape::convex_polygon(pts.clone(), f, egui::Stroke::NONE));
                            }
                            if let Some(c) = p.stroke.as_deref().and_then(|c| hex_color(c, p.alpha)) {
                                let mut line = pts;
                                if sub.closed
                                    && let Some(first) = line.first().copied()
                                {
                                    line.push(first);
                                }
                                let w = ((p.w * z) as f32).max(1.0);
                                painter.add(egui::Shape::line(line, egui::Stroke::new(w, c)));
                            }
                        }
                    }
                    Item::Text(t) => {
                        let Some(c) = hex_color(&t.color, t.alpha) else { continue };
                        let (lines, _angle) = place_text(&t);
                        let size = ((t.size * z) as f32).max(4.0);
                        for l in lines {
                            painter.text(at(l.x, l.y), egui::Align2::LEFT_BOTTOM, &l.s, egui::FontId::proportional(size), c);
                        }
                    }
                    Item::Image(im) => {
                        let (a, b) = (at(im.bbox[0], im.bbox[1]), at(im.bbox[2], im.bbox[3]));
                        let r = Rect::from_two_pos(a, b);
                        match self.pics.get(&pic_key(&im.src)).cloned().flatten() {
                            Some(tex) => {
                                let alpha = if im.alpha.is_finite() { im.alpha.clamp(0.0, 1.0) } else { 1.0 };
                                let tint = Color32::from_white_alpha((alpha * 255.0).round() as u8);
                                painter.image(tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), tint);
                            }
                            None => {
                                painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, Color32::from_gray(140)), egui::StrokeKind::Inside);
                            }
                        }
                    }
                }
            }
        }
    }

    /// A picture's texture (a data URL decoded once, under cc-io-markup `picture`'s limits; None when unreadable).
    pub fn picture_texture(&mut self, ctx: &egui::Context, src: &str) -> Option<egui::TextureHandle> {
        let k = pic_key(src);
        if let Some(t) = self.pics.get(&k) {
            return t.clone();
        }
        if self.pics.len() > 256 {
            self.pics.clear();
        }
        let tex = cc_io_markup::picture::decode_rgba(src).and_then(|(w, h, rgba)| {
            let size = [usize::try_from(w).ok()?, usize::try_from(h).ok()?];
            (rgba.len() == size[0].checked_mul(size[1])?.checked_mul(4)?).then(|| {
                let img = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                ctx.load_texture(format!("mc-pic-{k}"), img, egui::TextureOptions::LINEAR)
            })
        });
        self.pics.insert(k, tex.clone());
        tex
    }

    /// How many markups the open page has (the shown markups of the sheet, notes included when they show).
    pub fn page_markups(&self) -> usize {
        self.cur.page_keys.get(self.page).map_or(0, |k| self.store.every_on(k).into_iter().filter(|m| self.store.shown(m)).count())
    }

    /// TakeoffCraft's panel for the open sheet.
    pub fn takeoff_panel(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        let key = self.takeoff.sheet(self.page);
        let uu = self.cur.pages.get(self.page).map_or(1.0, |p| p.user_unit);
        let size = self.cur.pages.get(self.page).map(takeoff_page_size_of);
        self.takeoff_cad_layers(ui, t);
        self.takeoff.panel(ui, t, &key, uu, size.as_ref());
        self.takeoff.geom_bar(ui, t, &key);
        self.takeoff.recovery_window(ui, t);
        self.takeoff.bids_row(ui, t);
        self.signoff_row(ui, t);
        ui.separator();
        self.takeoff_compare_panel(ui, t);
        self.bids_windows(ui.ctx(), t);
        self.signoff_windows(ui.ctx(), t);
        self.takeoff.takeoff_units_dialog(ui.ctx());
        self.takeoff.carbon_dialog(ui.ctx(), t);
        self.takeoff.supply_dialog(ui.ctx(), t);
        self.takeoff.tagqty_dialog(ui.ctx(), t);
        self.takeoff_cad_dialog(ui.ctx(), t);
        self.takeoff.learn_dialog(ui.ctx(), t);
        self.takeoff.prices_dialog(ui.ctx(), t);
        // a learned symbol's search the dialog or the offer bar asked for
        if let Some((id, all)) = self.takeoff.learn.find_want.take() {
            self.run_learn_find(&id, all, true);
        }
        if self.takeoff.learn.want_pick {
            self.takeoff.learn.want_pick = false;
            self.want_pick = Some("learn-project");
        }
        if self.takeoff.prices_ui.want_pick {
            self.takeoff.prices_ui.want_pick = false;
            self.want_pick = Some("prices-project");
        }
        if self.takeoff.supply.want_import {
            self.takeoff.supply.want_import = false;
            self.want_pick = Some("supply-import");
        }
        if self.takeoff.tagqty.want_pick {
            self.takeoff.tagqty.want_pick = false;
            self.want_pick = Some("tagqty-import");
        }
        if self.takeoff.want_quantities_pick {
            self.takeoff.want_quantities_pick = false;
            self.want_pick = Some("quantities-import");
        }
        if self.takeoff.supply.export.take().is_some() {
            let state = self.takeoff.tk.state.clone();
            let text = crate::takeoffsupply::order_csv(&state);
            self.outbox.push(("supply-order.csv".into(), text.into_bytes()));
        }
        if self.takeoff.carbon.want_import {
            self.takeoff.carbon.want_import = false;
            self.want_pick = Some("carbon-import");
        }
        if let Some(kind) = self.takeoff.carbon.export.take() {
            let state = self.takeoff.tk.state.clone();
            let est = cc_takeoff::model::base_estimate(&state).to_json();
            let items = cc_takeoff::jv::arr(state.get("items")).cloned().unwrap_or_default();
            if kind == "factors" {
                let rows = cc_takeoff::carbon::table_of(state.get("carbon"));
                let json = cc_takeoff::carbon_factors::table_json(&rows);
                self.outbox.push(("carbon-factors.json".into(), json.into_bytes()));
            } else if kind == "csv" {
                let res = cc_takeoff::carbon::calc_carbon(&est, &items, state.get("carbon"));
                let csv = cc_takeoff::carbon::carbon_csv(&res, None);
                self.outbox.push(("carbon.csv".into(), csv.into_bytes()));
            } else {
                let pr = cc_takeoff::carbon::price_rows(&est, &items);
                let rows = pr.get("rows").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                let csv = cc_takeoff::carbon::price_table_csv(&rows);
                self.outbox.push(("price-table.csv".into(), csv.into_bytes()));
            }
        }
        if std::mem::take(&mut self.takeoff.want_3d) {
            let on = self.d3.is_none();
            self.toggle3d(on);
        }
    }

    /// Auto count on the open sheet for the symbol boxed from `a` to `b` (PDF user space). The search runs here
    /// (scripts, the web build) or, with `background` on the desktop, on its own thread (as the JS uses a worker): the
    /// result is picked up by `poll_autocount`.
    pub fn run_autocount(&mut self, sheet: &str, a: [f64; 2], b: [f64; 2], background: bool) {
        if !self.takeoff.ensure_count() {
            return;
        }
        let Some(info) = self.cur.pages.get(self.page).cloned() else { return };
        let item = self.takeoff.item.clone().unwrap_or_default();
        let own = self.takeoff.own_counts(sheet);
        let any = self.takeoff.ac_any;
        #[cfg(not(target_arch = "wasm32"))]
        if background {
            // the thread opens its own copy of the PDF (the reader's document is not shared across threads)
            let bytes = std::sync::Arc::clone(&self.cur.bytes);
            let sheet = sheet.to_string();
            let (tx, rx) = std::sync::mpsc::channel();
            let spawned = std::thread::Builder::new().name("autocount".into()).spawn(move || {
                let r = pdfread::open(&bytes).and_then(|doc| crate::autocount::run(&doc, &info, &item, &sheet, (a, b), any, &own));
                let _ = tx.send(r);
            });
            match spawned {
                Ok(_) => {
                    self.takeoff.ac_job = Some(rx);
                    self.takeoff.message = cc_takeoff::i18n::t("ac.searching.one");
                }
                Err(e) => self.takeoff.message = e.to_string(),
            }
            return;
        }
        let _ = background;
        let r = crate::autocount::run(&self.cur.doc, &info, &item, sheet, (a, b), any, &own);
        self.finish_autocount(r);
    }

    fn finish_autocount(&mut self, r: Result<crate::autocount::AutoCount, String>) {
        match r {
            Ok(ac) => {
                // learn-ui.js `find`: the same review, its status line naming the symbol
                self.takeoff.message = if ac.learned.is_some() {
                    let name = crate::takeofflearn::find_item_name(&self.takeoff.tk, &ac);
                    if ac.visible().is_empty() {
                        cc_takeoff::i18n::tf("sx.su811.find.none", &[("item", cc_takeoff::i18n::F::S(name))])
                    } else {
                        cc_takeoff::i18n::tf("sx.su811.find.done", &[("item", cc_takeoff::i18n::F::S(name))])
                    }
                } else if ac.visible().is_empty() {
                    cc_takeoff::i18n::t("ac.none")
                } else {
                    format!("{} ({:.0} ms)", cc_takeoff::i18n::t("ac.done"), ac.ms)
                };
                self.takeoff.ac = Some(ac);
            }
            Err(e) => self.takeoff.message = e,
        }
    }

    /// The Learned dialog's `find(sym, all)` (learn-ui.js): the learned symbol's template over this sheet or every
    /// open sheet, through the Auto count review (`cc_io_takeoff::learn_page::find_run`); the person still accepts
    /// every mark. Runs here (scripts, the web build) or on its own thread on the desktop, as Auto count does.
    pub fn run_learn_find(&mut self, id: &str, all: bool, background: bool) {
        if self.takeoff.autocount_running() {
            return;
        }
        // discardAutoCount: a review already open is dropped
        self.takeoff.ac = None;
        let l = self.takeoff.learn_state();
        let Some(sym) =
            cc_takeoff::jv::arr(l.get("symbols")).and_then(|s| s.iter().find(|x| cc_takeoff::jv::str(x.get("id")) == Some(id)).cloned())
        else {
            return;
        };
        let cur_key = self.takeoff.sheet(self.page);
        let sym_name = cc_takeoff::jv::to_string(sym.get("item").and_then(|i| i.get("name")));
        let item = self
            .takeoff
            .tk
            .items()
            .iter()
            .find(|i| {
                cc_takeoff::model::kinds_of(Some(i)).iter().any(|k| k == "count")
                    && cc_takeoff::jv::to_string(i.get("name")).trim().to_lowercase() == sym_name.trim().to_lowercase()
            })
            .and_then(|i| cc_takeoff::jv::str(i.get("id")).map(str::to_string));
        let mut targets: Vec<cc_io_takeoff::learn_page::FindSheet> = Vec::new();
        for f in self.files() {
            let hash = f.hash().to_string();
            for (i, info) in f.pages.iter().enumerate() {
                let key = format!("{hash}:{i}");
                if !all && key != cur_key {
                    continue;
                }
                let ft = self.takeoff.ft_per_unit(&key);
                targets.push(cc_io_takeoff::learn_page::FindSheet { key, info: info.clone(), bytes: std::sync::Arc::clone(&f.bytes), ft });
            }
        }
        let n_targets = targets.len();
        if n_targets == 0 || cc_takeoff::learn::unpack_template(sym.get("tpl").unwrap_or(&Value::Null)) == Value::Null {
            self.takeoff.message = cc_takeoff::i18n::t("sx.su811.find.nosheet");
            return;
        }
        let state = self.takeoff.tk.state.clone();
        #[cfg(not(target_arch = "wasm32"))]
        if background {
            let (tx, rx) = std::sync::mpsc::channel();
            let sym2 = sym.clone();
            let item2 = item.clone();
            let spawned = std::thread::Builder::new().name("learn-find".into()).spawn(move || {
                let r = cc_io_takeoff::learn_page::find_run(&state, &sym2, item2.as_deref(), &targets)
                    .map(|out| crate::takeofflearn::find_ac(&sym2, item2.as_deref(), all, &out))
                    .map_err(|e| cc_takeoff::i18n::tf("ac.failed", &[("reason", cc_takeoff::i18n::F::S(e))]));
                let _ = tx.send(r);
            });
            match spawned {
                Ok(_) => {
                    self.takeoff.ac_job = Some(rx);
                    let fills = [
                        ("item", cc_takeoff::i18n::F::S(sym_name)),
                        ("i", cc_takeoff::i18n::F::N(1.0)),
                        ("n", cc_takeoff::i18n::F::N(n_targets as f64)),
                    ];
                    self.takeoff.message = cc_takeoff::i18n::tf("sx.su811.find.running", &fills);
                }
                Err(e) => self.takeoff.message = e.to_string(),
            }
            return;
        }
        let _ = background;
        let r = cc_io_takeoff::learn_page::find_run(&state, &sym, item.as_deref(), &targets)
            .map(|out| crate::takeofflearn::find_ac(&sym, item.as_deref(), all, &out))
            .map_err(|e| cc_takeoff::i18n::tf("ac.failed", &[("reason", cc_takeoff::i18n::F::S(e))]));
        self.finish_autocount(r);
    }

    /// A background search that has finished becomes the review; while one runs the view keeps repainting.
    pub fn poll_autocount(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(rx) = self.takeoff.ac_job.as_ref() {
            match rx.try_recv() {
                Ok(r) => {
                    self.takeoff.ac_job = None;
                    self.finish_autocount(r);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(50)),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.takeoff.ac_job = None;
                    self.takeoff.message = cc_takeoff::i18n::tf("ac.failed", &[("reason", cc_takeoff::i18n::F::S("stopped".into()))]);
                }
            }
        }
        let _ = ctx;
    }

    /// Whether a background search is running.
    pub fn autocount_busy(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.takeoff.ac_job.is_some();
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// Whether a Count everything search is running (its phase, or its thread on the desktop).
    pub fn ca_busy(&self) -> bool {
        self.takeoff.ca_job_active() || self.takeoff.ca.as_ref().is_some_and(|c| c.phase == crate::countall_ui::Phase::Run)
    }

    /// Count everything's `open(sheet, a, b)` / `readBox`: the legend boxed in PDF user space on `sheet` is read
    /// (rasterized ink + the page's positioned text, `countall_ui::read_box`) and its symbols open the review. A
    /// failure is shown in the message line, as `ctx.status(r.why)` does, and returns the reason.
    pub fn countall_read_box(&mut self, sheet: &str, a: [f64; 2], b: [f64; 2]) -> Result<(), String> {
        let (hash, idx) = sheet.split_once(':').unwrap_or((sheet, "0"));
        let idx = idx.parse::<usize>().unwrap_or(0);
        self.takeoff.message = cc_takeoff::i18n::t("eg67.reading");
        let r = {
            let files = self.files();
            match files.iter().find(|f| f.hash() == hash) {
                None => Err(cc_takeoff::i18n::tf("eg67.err.failed", &[("reason", cc_takeoff::i18n::F::S("no such sheet".into()))])),
                Some(f) => match f.pages.get(idx) {
                    None => Err(cc_takeoff::i18n::tf("eg67.err.failed", &[("reason", cc_takeoff::i18n::F::S("no such page".into()))])),
                    Some(info) => crate::countall_ui::read_box(&f.doc, info, f.bytes.as_slice(), sheet, a, b),
                },
            }
        };
        match r {
            Ok(read) => {
                self.takeoff.ca = Some(crate::countall_ui::CountAllUi::new(sheet, &read, crate::autocount::THRESHOLD));
                self.takeoff.ca_box = None;
                let line = self.takeoff.ca.as_ref().map(crate::countall_ui::CountAllUi::read_line).unwrap_or_default();
                self.takeoff.message = line;
                Ok(())
            }
            Err(why) => {
                self.takeoff.ca = None;
                self.takeoff.ca_box = None;
                self.takeoff.message = why.clone();
                Err(why)
            }
        }
    }

    /// Count everything's `start()`: the legend's symbols on every open sheet (`countall_ui::run_job` over
    /// `run_count_all`). The window runs it on its own thread (`background`) or inline (scripts, the web build); the
    /// result is picked up by [`Self::poll_countall`].
    pub fn start_countall(&mut self, background: bool) -> bool {
        if self.takeoff.ca_job_active() {
            return false;
        }
        let (entries, w, any, legend) = {
            let Some(ca) = self.takeoff.ca.as_mut() else { return false };
            if ca.phase == crate::countall_ui::Phase::Run {
                return false;
            }
            // drive.start: a finished run starts again from the review (the any-angle setting may have changed)
            if ca.phase == crate::countall_ui::Phase::Results {
                ca.phase = crate::countall_ui::Phase::Review;
            }
            ca.phase = crate::countall_ui::Phase::Run;
            ca.progress = 0.0;
            ca.at.clear();
            ca.hits.clear();
            (ca.entries.clone(), ca.w, ca.any_angle, json!({"key": ca.legend_sheet, "box": ca.box_}))
        };
        let mut sheets = Vec::new();
        for f in self.files() {
            let hash = f.hash().to_string();
            for (i, info) in f.pages.iter().enumerate() {
                let key = format!("{hash}:{i}");
                let ft = self.takeoff.ft_per_unit(&key);
                sheets.push(crate::countall_ui::SheetInput { key, info: info.clone(), bytes: std::sync::Arc::clone(&f.bytes), ft });
            }
        }
        if sheets.is_empty() {
            self.finish_countall(Err("no sheet is open".into()));
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if background {
            match crate::countall_ui::spawn_run(entries, w, legend, any, sheets) {
                Ok(job) => {
                    self.takeoff.ca_job = Some(job);
                    return true;
                }
                Err(e) => {
                    self.finish_countall(Err(e));
                    return false;
                }
            }
        }
        let _ = background;
        match crate::countall_ui::run_job(&entries, w, &legend, any, &sheets, &|_, _| {}) {
            Ok(r) => {
                self.finish_countall(Ok(r));
                true
            }
            Err(e) => {
                self.finish_countall(Err(e));
                false
            }
        }
    }

    /// A finished Count everything run (or its failure): the session takes the finds and the message line says how
    /// many on how many sheets (`eg67.done`).
    fn finish_countall(&mut self, r: Result<Value, String>) {
        match r {
            Ok(v) => {
                let n = self.takeoff.sheet_order().len();
                if let Some(ca) = self.takeoff.ca.as_mut() {
                    ca.apply_run(&v);
                    self.takeoff.message = ca.done_line(n);
                }
            }
            Err(e) => {
                if let Some(ca) = self.takeoff.ca.as_mut() {
                    ca.phase = crate::countall_ui::Phase::Review;
                }
                self.takeoff.message = cc_takeoff::i18n::tf("eg67.err.failed", &[("reason", cc_takeoff::i18n::F::S(e))]);
            }
        }
    }

    /// A background Count everything search's messages: progress into the session, a finished run into the review.
    pub fn poll_countall(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        loop {
            if self.takeoff.ca_job.is_none() {
                break;
            }
            let msg = self.takeoff.ca_job.as_ref().map(|j| j.rx.try_recv());
            match msg {
                Some(Ok(crate::countall_ui::JobMsg::Progress(f, k))) => {
                    if let Some(ca) = self.takeoff.ca.as_mut() {
                        ca.progress(f, &k);
                    }
                }
                Some(Ok(crate::countall_ui::JobMsg::Done(r))) => {
                    self.takeoff.ca_job = None;
                    self.finish_countall(r);
                    break;
                }
                Some(Err(std::sync::mpsc::TryRecvError::Empty)) => break,
                Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                    self.takeoff.ca_job = None;
                    self.finish_countall(Err("stopped".into()));
                    break;
                }
                None => break,
            }
        }
    }

    /// A TakeoffCraft export of this plan set (see `TakeoffMode::export_file`).
    pub fn takeoff_export(&self, kind: &str, now_ms: f64) -> Result<(String, Vec<u8>), String> {
        self.takeoff.export_file(kind, self.cur.hash(), &self.cur.bytes, &self.cur.name, now_ms, self.zone)
    }

    /// TakeoffCraft's exports as the JS writes them: the marked PDF once per file that has marks (exportPdf), the
    /// others once.
    pub fn takeoff_exports(&self, kind: &str, now_ms: f64) -> Result<Vec<(String, Vec<u8>)>, String> {
        if kind != "pdf" {
            return self.takeoff_export(kind, now_ms).map(|x| vec![x]);
        }
        let with: Vec<&PdfFile> = self.files().into_iter().filter(|f| self.takeoff.has_marks(f.hash())).collect();
        if with.is_empty() {
            return Err(cc_takeoff::i18n::t("export.pdf.none"));
        }
        with.iter().map(|f| self.takeoff.export_file("pdf", f.hash(), &f.bytes, &f.name, now_ms, self.zone)).collect()
    }

    /// The open sheet's key ("f1:<index>"): what its markups name.
    pub fn sheet_key(&self) -> String {
        self.cur.page_keys.get(self.page).cloned().unwrap_or_else(|| format!("f1:{}", self.page))
    }

    /// A sheet's page view box (crop ∩ media box) among the open files (`sheetByKey(key)?.page.view`).
    pub fn sheet_view_box(&self, key: &str) -> Option<[f64; 4]> {
        self.files().into_iter().find_map(|f| f.page_keys.iter().position(|k| k == key).and_then(|i| f.page_views.get(i)).map(|(v, _)| *v))
    }

    /// `store.offPage(m)` (markupcraft.js): a markup wholly beside the sheet, on the pasteboard, counts as a note
    /// whatever it is. A foreign annotation is never one.
    pub fn off_page(&self, m: &cc_markup::model::Markup) -> bool {
        if m.kind == "foreign" {
            return false;
        }
        let Some(v) = self.sheet_view_box(m.sheet()) else { return false };
        let Some(b) = m.rough_box() else { return false };
        b[2] < v[0] || b[0] > v[2] || b[3] < v[1] || b[1] > v[3]
    }

    /// `store.isShared(m)`: a regular markup not wholly on the pasteboard is the only kind that may leave the app.
    pub fn is_shared_markup(&self, m: &cc_markup::model::Markup) -> bool {
        m.is_shared(self.off_page(m))
    }

    /// `view.zoomTo(box, fill)` (viewer.js): centre the user-space box in the view at the zoom that fits `fill`
    /// of the view; the smallest box side is 20 viewport units. Does nothing before the view has a size.
    pub fn zoom_to_box(&mut self, b: [f64; 4], fill: f64) {
        let Some(view) = self.view_size else { return };
        let info = self.cur.pages.get(self.page).cloned();
        let tr = info.as_ref().map_or([1.0, 0.0, 0.0, -1.0, 0.0, 0.0], |i| i.transform);
        let (ax, ay) = pdfread::to_viewport(&tr, b[0], b[1]);
        let (bx, by) = pdfread::to_viewport(&tr, b[2], b[3]);
        let bw = (bx - ax).abs().max(20.0);
        let bh = (by - ay).abs().max(20.0);
        let (vw, vh) = info.as_ref().map_or((612.0, 792.0), |i| (i.width.max(1e-6), i.height.max(1e-6)));
        // clampZ: no smaller than a quarter of the fit, capped at 5 %, and no larger than 64 px per point
        let fit_z = (f64::from(view.x) / vw).min(f64::from(view.y) / vh);
        let lo = (fit_z * 0.25).min(0.05);
        let z = (f64::from(view.x) * fill / bw).min(f64::from(view.y) * fill / bh).clamp(lo, ZOOM_MAX);
        self.zoom = z;
        let cx = (ax + bx) / 2.0;
        let cy = (ay + by) / 2.0;
        self.pan = Vec2::new((f64::from(view.x) / 2.0 - cx * z) as f32, (f64::from(view.y) / 2.0 - cy * z) as f32);
        self.fitted = true;
    }

    /// A screen point → PDF user space of the open page.
    pub(crate) fn to_pdf(&self, origin: Pos2, p: Pos2) -> [f64; 2] {
        let tr = self.cur.pages.get(self.page).map_or([1.0, 0.0, 0.0, -1.0, 0.0, 0.0], |i| i.transform);
        let (x, y) = pdfread::to_pdf(&tr, f64::from(p.x - origin.x) / self.zoom, f64::from(p.y - origin.y) / self.zoom);
        [x, y]
    }

    /// The marked-up copy, as markupcraft.js `bake`: every sheet's markups as annotations with its scale (a sheet
    /// without one clears the file's), its badge size and typed sheet name; typed sheet numbers become page labels;
    /// the file's own annotations MarkupCraft read are rewritten; layers and columns travel. "<name>-marked.pdf".
    pub fn save_marked(&mut self, now_ms: f64) -> Result<(String, Vec<u8>), String> {
        self.sync_shell();
        let now = self.clock.unwrap_or(now_ms);
        self.cur.bake(&self.store, now, None, &self.link_sheets())
    }

    /// Put the issues history into the open file's shell before it is written.
    fn sync_shell(&mut self) {
        let mut sh = match self.cur.shell.clone() {
            Some(serde_json::Value::Object(o)) => serde_json::Value::Object(o),
            Some(other) => other,
            None => serde_json::Value::Object(serde_json::Map::new()),
        };
        if let Some(o) = sh.as_object_mut() {
            o.insert("issues".into(), self.issues.history.clone());
        }
        self.cur.shell = Some(sh);
    }

    /// Save as markupcraft.js saveFiles: one file → it; several → the files with changes (or the open one when none
    /// has): a marked-up copy of each. Saved sheets are no longer dirty.
    pub fn save_files(&mut self, now_ms: f64) -> Result<Vec<(String, Vec<u8>)>, String> {
        self.sync_shell();
        let now = self.clock.unwrap_or(now_ms);
        let files = self.files();
        let dirty = |f: &PdfFile| self.store.dirty_sheets.iter().any(|k| k.starts_with(&format!("{}:", f.id)));
        let mut targets: Vec<&PdfFile> = if files.len() == 1 { files } else { files.into_iter().filter(|f| dirty(f)).collect() };
        if targets.is_empty() {
            targets.push(&self.cur);
        }
        let links = self.link_sheets();
        let out = targets.iter().map(|f| f.bake(&self.store, now, None, &links)).collect::<Result<Vec<_>, String>>()?;
        let ids: Vec<String> = targets.iter().map(|f| format!("{}:", f.id)).collect();
        self.store.dirty_sheets.retain(|k| !ids.iter().any(|p| k.starts_with(p)));
        Ok(out)
    }

    /// The markup tool bar (above the sheet): tools, colour, the text a Text markup gets, undo / redo, delete.
    pub fn tool_bar(&mut self, ui: &mut egui::Ui, t: &Tokens) -> bool {
        let mut save = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (m, label) in [("markup", t0("input.m.markup")), ("takeoff", cc_takeoff::i18n::t("group.takeoff"))] {
                if crate::shell::tab(ui, t, &label, self.mode == m).clicked() {
                    self.mode = m;
                    self.takeoff.pts.clear();
                }
            }
            if self.mode == "takeoff" {
                ui.add_space(12.0);
                ui.label(egui::RichText::new(cc_takeoff::i18n::t("stage.canvas")).color(t.text_dim));
            }
        });
        if self.mode == "takeoff" {
            // TakeoffCraft's tools as 0.7's toolbar
            let groups = self.takeoff.toolbar_groups();
            let app_c = t.app("takeoffcraft");
            let mut act: Option<String> = None;
            let mut notes: Option<egui::Response> = None;
            let mut edit: Option<egui::Response> = None;
            ui.vertical(|ui| {
                for (id, resp) in crate::shell::toolbar(ui, t, app_c, "tk-tb", &groups) {
                    if id == "menu:notes" {
                        notes = Some(resp);
                    } else if id == "menu:edit" {
                        edit = Some(resp);
                    } else if resp.clicked() {
                        act = Some(id);
                    }
                }
            });
            if let Some(resp) = notes {
                egui::Popup::menu(&resp).show(|ui| self.takeoff.notes_menu(ui));
            }
            let sheet = self.takeoff.sheet(self.page);
            if let Some(resp) = edit {
                egui::Popup::menu(&resp).show(|ui| self.takeoff.edit_menu(ui, &sheet));
            }
            if let Some(id) = act {
                self.takeoff.toolbar_click(&id, &sheet);
            }
            egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| self.tk_snap_row(ui, t));
            if self.takeoff.arc {
                let cur = self.takeoff.arc_method.clone();
                let mut pick: Option<&'static str> = None;
                egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let l = ui.label(egui::RichText::new(cc_takeoff::i18n::t("arc.method")).small());
                        egui::ComboBox::from_id_salt("tk-arc-method")
                            .selected_text(cc_takeoff::i18n::t(&format!("arc.m.{}", cur.to_lowercase())))
                            .show_ui(ui, |ui| {
                                for m in crate::markuparc::tkarc::METHOD_ORDER {
                                    if ui.selectable_label(cur == m, cc_takeoff::i18n::t(&format!("arc.m.{}", m.to_lowercase()))).clicked()
                                    {
                                        pick = Some(m);
                                    }
                                }
                            })
                            .response
                            .labelled_by(l.id)
                            .on_hover_text(cc_takeoff::i18n::t("arc.method.title"));
                        if let Some(m) = pick {
                            self.takeoff.arc_set_method(m);
                        }
                        let ask = self.takeoff.arc_role().map(|r| cc_takeoff::i18n::t(&format!("arc.ask.{r}"))).unwrap_or_default();
                        if !ask.is_empty() {
                            ui.label(egui::RichText::new(ask).small().color(t.text_dim));
                        }
                    });
                });
            }
            return save;
        }
        {
            let key = self.sheet_key();
            // 0.7's toolbar (ui.inc `$__tools`): Select, Draw, Revise, Annotate, Measure, Edit; then the colours, the
            // scale, the pages and Save on the row under it
            use crate::shell::{Tool, ToolGroup};
            const GROUPS: &[(&str, &[(&str, &str)])] = &[
                ("group.select", &[("select", "cursor"), ("pan", "hand-index-thumb"), ("content", "vector-pen")]),
                (
                    "group.draw",
                    &[
                        ("pen", "pencil"),
                        ("highlight", "highlighter"),
                        ("line", "slash-lg"),
                        ("arrow", "arrow-up-right"),
                        ("arc", "bezier2"),
                        ("rect", "square"),
                        ("ellipse", "circle"),
                        ("polyline", "activity"),
                        ("polygon", "pentagon"),
                    ],
                ),
                ("group.revise", &[("cloudrect", "cloud"), ("cloud", "cloud-haze2")]),
                ("group.annotate", &[("callout", "chat-left-text"), ("text", "type"), ("note", "sticky"), ("stamp", "patch-check")]),
                (
                    "group.measure",
                    &[("calibrate", "rulers"), ("measure", "arrows"), ("angle", "triangle"), ("area", "bounding-box"), ("count", "hash")],
                ),
            ];
            let mut groups: Vec<ToolGroup> = GROUPS
                .iter()
                .map(|(g, tools)| ToolGroup {
                    label: t0(g),
                    tools: tools
                        .iter()
                        .filter(|(id, _)| crate::markuptools::TOOLS.contains(id))
                        .map(|(id, icon)| {
                            Tool::new(*id, icon, crate::markuptools::tool_label(id))
                                .tip(t0(&format!("tool.{id}.title")))
                                .on(self.tools.tool == *id)
                        })
                        .collect(),
                })
                .collect();
            groups.push(ToolGroup {
                label: t0("group.edit"),
                tools: vec![
                    Tool::new("act:undo", "arrow-counterclockwise", t0("tool.undo")).enabled(if self.live_on {
                        self.live_can.0
                    } else {
                        !self.store.undo_stack.is_empty()
                    }),
                    Tool::new("act:redo", "arrow-clockwise", t0("tool.redo")).enabled(if self.live_on {
                        self.live_can.1
                    } else {
                        !self.store.redo_stack.is_empty()
                    }),
                    Tool::new("act:copy", "copy", t0("menu.copy")).enabled(self.has_copyable()),
                    Tool::new("act:paste", "clipboard-plus", t0("menu.paste")).enabled(self.has_clip()),
                    Tool::new("menu:more", "three-dots", t0("menu.more")),
                ],
            });
            let app_c = t.app("markupcraft");
            let mut act: Option<String> = None;
            let mut more: Option<egui::Response> = None;
            ui.vertical(|ui| {
                for (id, resp) in crate::shell::toolbar(ui, t, app_c, "mk-tb", &groups) {
                    if id == "menu:more" {
                        more = Some(resp);
                    } else if resp.clicked() {
                        act = Some(id);
                    }
                }
            });
            if let Some(resp) = more {
                egui::Popup::menu(&resp).show(|ui| {
                    // the Content tool's own selection (base-ui.js): the Edit menu's commands act on it
                    let content = self.tools.tool == "content";
                    let sel = if content { !self.baseui.sel.is_empty() } else { !self.tools.sel.is_empty() };
                    if ui.add_enabled(sel, crate::shell::Btn::new(t0("menu.cut"))).clicked() {
                        if content {
                            self.content_copy("cut");
                        } else {
                            self.cut();
                        }
                        ui.close();
                    }
                    if ui.add_enabled(self.has_clip(), crate::shell::Btn::new(t0("menu.paste_in_place"))).clicked() {
                        self.paste("place", None);
                        ui.close();
                    }
                    if ui.add(crate::shell::Btn::new(t0("menu.copy_area"))).clicked() {
                        // Edit › More › Copy an area of the page… (`copy-area`: setTool('areacopy'))
                        let key = self.sheet_key();
                        self.tools.set_tool(&mut self.store, &key, "areacopy");
                        self.area_sync();
                        ui.close();
                    }
                    if ui.add_enabled(sel, crate::shell::Btn::new(t0("menu.duplicate"))).clicked() {
                        if content {
                            self.content_duplicate();
                        } else {
                            self.duplicate();
                        }
                        ui.close();
                    }
                    if ui.add_enabled(sel, crate::shell::Btn::new(t0("menu.delete"))).clicked() {
                        if content {
                            self.base_key_delete();
                        } else {
                            self.tools.delete_selected(&mut self.store);
                        }
                        ui.close();
                    }
                    if ui.add_enabled(sel, crate::shell::Btn::new(t0("stamp.save"))).on_hover_text(t0("stamp.save.title")).clicked() {
                        self.save_stamp_action();
                        ui.close();
                    }
                    if ui.add(crate::shell::Btn::new(t0("menu.select_all"))).clicked() {
                        if content {
                            self.base_key_select_all();
                        } else {
                            self.select_all();
                        }
                        ui.close();
                    }
                    if ui.add_enabled(sel, crate::shell::Btn::new(t0("menu.select_none"))).clicked() {
                        if content {
                            self.baseui.select(Vec::new());
                        } else {
                            self.tools.sel.clear();
                        }
                        ui.close();
                    }
                });
            }
            match act.as_deref() {
                Some("act:live") => self.want_live = true,
                Some("act:undo") => self.history(false),
                Some("act:redo") => self.history(true),
                Some("act:copy") => {
                    if self.tools.tool == "content" {
                        self.content_copy("copy");
                    } else {
                        self.copy("copy");
                    }
                }
                Some("act:paste") => {
                    self.paste("offset", None);
                }
                Some(id) => {
                    if let Some(tid) = crate::markuptools::TOOLS.iter().find(|x| **x == id) {
                        self.tools.set_tool(&mut self.store, &key, tid);
                    }
                }
                None => {}
            }
        }
        egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                // quick colours: the Properties panel's colour for the selection, or for the tool's next markups
                for c in crate::markuptools::COLORS {
                    let col = hex_color(c, 1.0).unwrap_or(Color32::RED);
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    ui.painter().rect_filled(r, 2.0, col);
                    if resp.on_hover_text(t0("props.color")).clicked() {
                        let _ = self.tools.style_edit(&mut self.store, "color", c);
                    }
                }
                ui.separator();
                self.scale_row(ui);
                self.pages_menu(ui);
                // 0.16.0 ui.inc File group: New = blank pages to mark up without opening a PDF (`newBlank`)
                if ui.add(crate::shell::Btn::new(t0("tool.new"))).on_hover_text(t0("tool.new.title")).clicked() {
                    self.want_new = true;
                }
                if ui.add(crate::shell::Btn::new(t0("tool.save"))).on_hover_text(t0("tool.save.title")).clicked() {
                    save = true;
                }
                if ui.add(crate::shell::Btn::new(t0("tool.print"))).on_hover_text(t0("tool.print.title")).clicked()
                    && let Err(e) = self.print_start(false)
                {
                    self.tools.message = e;
                }
                if ui.add(crate::shell::Btn::new(t0("tool.close"))).on_hover_text(t0("tool.close.title")).clicked() {
                    self.close_start();
                }
            })
        });
        if self.tools.tool == "arc" {
            let cur = self.tools.arc_method.clone();
            let mut pick: Option<&'static str> = None;
            egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let l = ui.label(egui::RichText::new(t0("arc.method")).small());
                    egui::ComboBox::from_id_salt("mc-arc-method")
                        .selected_text(t0(&format!("arc.method.{}", cur.to_lowercase())))
                        .show_ui(ui, |ui| {
                            for m in cc_markup::arc_tool::ARC_METHODS {
                                if ui.selectable_label(cur == m, t0(&format!("arc.method.{}", m.to_lowercase()))).clicked() {
                                    pick = Some(m);
                                }
                            }
                        })
                        .response
                        .labelled_by(l.id)
                        .on_hover_text(t0("arc.method.title"));
                    if let Some(m) = pick {
                        self.tools.arc_method_set(m);
                    }
                    ui.label(egui::RichText::new(self.tools.arc_hint()).small().color(t.text_dim));
                });
            });
        }
        if self.tools.tool == "areacopy" && self.mode != "takeoff" {
            self.area_bar(ui, t);
        }
        save
    }

    /// The sheet's scale: the calibrate line's real distance (once one is drawn), a preset, or remove it.
    fn scale_row(&mut self, ui: &mut egui::Ui) {
        use cc_markup::units::{preset_calibration, scale_presets, units};
        let key = self.sheet_key();
        let cal = self.store.calibrations.get(&key).cloned();
        if self.tools.cal_len.is_some() {
            let label = ui.label(t0("cal.real"));
            let field = ui
                .add(crate::shell::field(&mut self.tools.cal_text).hint_text(t0("cal.placeholder")).desired_width(110.0))
                .labelled_by(label.id);
            let unit_name = units().into_iter().find(|(u, _)| *u == self.tools.cal_unit).map(|(_, n)| n).unwrap_or_default();
            egui::ComboBox::new("mc-cal-unit", t0("set.unit")).selected_text(unit_name).show_ui(ui, |ui| {
                for (u, name) in units() {
                    ui.selectable_value(&mut self.tools.cal_unit, u.to_string(), name);
                }
            });
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add(crate::shell::Btn::new(t0("cal.set"))).clicked() || enter {
                self.tools.apply_calibration(&mut self.store, &key);
            }
        }
        let shown = cal.as_ref().map_or_else(|| t0("status.scale.none"), |c| c.label.clone());
        let mut pick: Option<cc_markup::units::Cal> = None;
        egui::ComboBox::new("mc-scale", t0("props.scale")).selected_text(shown).show_ui(ui, |ui| {
            for (group, list, unit) in scale_presets() {
                ui.label(egui::RichText::new(group).strong().family(crate::theme::bold_family()));
                for (label, ratio) in list {
                    let on = cal.as_ref().is_some_and(|c| c.label == label);
                    if ui.selectable_label(on, label).clicked() {
                        pick = Some(preset_calibration(label, ratio, unit));
                    }
                }
            }
        });
        if let Some(c) = pick {
            self.tools.set_scale(&mut self.store, &key, Some(c));
        }
        if cal.is_some() && ui.add(crate::shell::Btn::new(t0("cal.remove"))).clicked() {
            self.tools.set_scale(&mut self.store, &key, None);
        }
    }

    /// What the status bar says.
    pub fn status(&self) -> String {
        let p = self.cur.pages.get(self.page);
        let label = p.map(|p| p.label.clone()).filter(|l| !l.is_empty()).unwrap_or_else(|| format!("{}", self.page + 1));
        // markupcraft.js's sheet nav (nav.label.sheet), zoom (nav.zoom) and hint (hint.zoom) words; the page size and
        // the render time are the fork's own numbers
        let mk = |k: &str, v: &[(&str, String)]| crate::lang::t(&crate::lang::MARKUPCRAFT, k, v);
        let sheet = mk("nav.label.sheet", &[("i", (self.page + 1).to_string()), ("n", self.cur.pages.len().to_string()), ("title", label)]);
        let hint = mk("hint.zoom", &[("space", "Space".into()), ("pgup", "Page Up".into()), ("pgdn", "Page Down".into())]);
        format!(
            "{}: {sheet} · {:.0} × {:.0} pt · {} {:.0}% · render {:.0} ms · {hint}",
            self.cur.name,
            p.map_or(0.0, |p| p.width),
            p.map_or(0.0, |p| p.height),
            mk("nav.zoom", &[]),
            self.zoom * 100.0,
            self.render_ms
        )
    }
}

/// Each page's view box and UserUnit, for TakeoffCraft's clipboard.
fn page_infos(tk: &mut crate::takeofftools::TakeoffMode, f: &PdfFile) {
    for (i, p) in f.pages.iter().enumerate() {
        tk.page_info.insert(cc_takeoff::model::sheet_key(f.hash(), i as f64), (p.view, p.user_unit));
    }
}

/// Timings of the sheet view's heavy paths (cadcraft-shot pdfbench; forks/tools/mkbench.mjs runs the JS the same way):
/// open, page 1 rendered at 1× and 2× (the file opened again each time, as pdf.js does), Save with 50 markups on page
/// 1, TakeoffCraft's marked PDF with 50 count marks. Best of `runs`, ms, as JSON.
pub fn bench(name: &str, bytes: &[u8], runs: usize) -> Result<String, String> {
    let best = |f: &mut dyn FnMut() -> Result<(), String>| -> Result<f64, String> {
        let mut b = f64::INFINITY;
        for _ in 0..runs.max(1) {
            let t0 = web_time::Instant::now();
            f()?;
            b = b.min(t0.elapsed().as_secs_f64() * 1000.0);
        }
        Ok(b)
    };
    let mut v: Option<PdfView> = None;
    let open = best(&mut || {
        v = Some(PdfView::open(name, bytes)?);
        Ok(())
    })?;
    let mut v = v.ok_or("pdfbench: no view")?;
    let mut render = [0.0; 2];
    for (i, sc) in [1.0, 2.0].into_iter().enumerate() {
        let ms = best(&mut || {
            let doc = pdfread::open(bytes)?;
            pdfread::render_rgba(&doc, 0, sc, true).map(|_| ())
        })?;
        if let Some(r) = render.get_mut(i) {
            *r = ms;
        }
    }
    let key = v.sheet_key();
    for i in 0..50u32 {
        let (cx, cy) = (f64::from(i % 10) * 60.0, f64::from(i / 10) * 60.0);
        let mut f = serde_json::Map::new();
        f.insert("id".into(), serde_json::json!(format!("b{i}")));
        f.insert("sheet".into(), serde_json::json!(key));
        f.insert("type".into(), serde_json::json!("rect"));
        f.insert("rect".into(), serde_json::json!([100.0 + cx, 100.0 + cy, 140.0 + cx, 140.0 + cy]));
        f.insert("created".into(), serde_json::json!("2026-10-18T00:00:00Z"));
        let m = cc_markup::model::make_markup(&mut v.store.env, &f);
        v.store.markups.insert(m.id.clone(), m);
    }
    let save = best(&mut || v.save_marked(0.0).map(|_| ()))?;
    let sheet = v.takeoff.sheet(0);
    v.takeoff.add_item("Outlets", "count");
    for i in 0..50u32 {
        v.takeoff.click(&sheet, [100.0 + f64::from(i) * 10.0, 200.0]);
    }
    let export = best(&mut || v.takeoff_export("pdf", 0.0).map(|_| ()))?;
    Ok(format!(
        "{{\"pages\":{},\"open\":{open:.3},\"render1\":{:.3},\"render2\":{:.3},\"save\":{save:.3},\"export\":{export:.3}}}",
        v.cur.pages.len(),
        render[0],
        render[1]
    ))
}

/// The key a picture's texture is kept under.
fn pic_key(src: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    src.hash(&mut h);
    h.finish()
}

/// "#rrggbb" (or "#rgb") with an alpha → a colour; None for anything else (a markup's colours are data from the file).
pub fn hex_color(s: &str, alpha: f64) -> Option<Color32> {
    // shapes.js names the sheet's own white "paper" (callout and note boxes)
    let h = if s == "paper" { "fff" } else { s.strip_prefix('#')? };
    let full: String = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect(),
        6 => h.to_string(),
        _ => return None,
    };
    let v = u32::from_str_radix(&full, 16).ok()?;
    let a = if alpha.is_finite() { alpha.clamp(0.0, 1.0) } else { 1.0 };
    Some(Color32::from_rgba_unmultiplied((v >> 16) as u8, (v >> 8) as u8, v as u8, (a * 255.0).round() as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_colours() {
        assert_eq!(hex_color("#e5322d", 1.0), Some(Color32::from_rgb(0xe5, 0x32, 0x2d)));
        assert_eq!(hex_color("#fff", 1.0), Some(Color32::WHITE));
        assert_eq!(hex_color("red", 1.0), None);
        assert_eq!(hex_color("#12345", 1.0), None);
    }

    /// files-ui.js applyDrawingScales (agents.js drawingScales): opening a drawing with a clean takeoff leaves it clean
    /// (the scales are one undo step that is not an unsaved change), and a dirty takeoff stays dirty, with the same
    /// step on its undo stack.
    #[test]
    fn opening_a_drawing_sets_scales_as_one_undo_step() {
        let blank =
            |grid: &str| cc_io_markup::pages::blank_pdf(Some(&serde_json::json!({ "paper": "letter", "grid": grid, "pages": 1 })), "", 0.0);
        let dxf: &[u8] = include_bytes!("../../../apps/cadcraft/cadcraft-serenity/sample/plan.dxf");
        // clean stays clean
        let mut v = PdfView::open("blank.pdf", &blank("square")).unwrap();
        let before = v.takeoff.tk.undo_stack.len();
        v.open_cad_file("plan.dxf", dxf).expect("drawing opens");
        assert_eq!(v.takeoff.message, "", "no refusal is hidden in the message line");
        assert_eq!(v.takeoff.tk.undo_stack.len(), before + 1, "the drawing's scales are one undo step");
        let label = v.takeoff.tk.undo_stack.last().map(|s| s.label.clone()).unwrap_or_default();
        assert!(label.contains("plan.dxf"), "{label}");
        assert!(!v.takeoff.tk.dirty(), "a clean takeoff stays clean after a drawing's scales are set");
        // dirty becomes one more undo step and stays dirty
        let mut v = PdfView::open("blank.pdf", &blank("none")).unwrap();
        v.takeoff.add_item("Doors", "count");
        assert!(v.takeoff.tk.dirty(), "the added item is unsaved");
        let before = v.takeoff.tk.undo_stack.len();
        v.open_cad_file("plan.dxf", dxf).expect("drawing opens");
        assert!(v.takeoff.tk.dirty(), "a dirty takeoff stays dirty");
        assert_eq!(v.takeoff.tk.undo_stack.len(), before + 1, "the scales are one undo step on top of the item");
        let last = v.takeoff.tk.undo_stack.last().map(|s| s.label.clone()).unwrap_or_default();
        assert!(last.contains("plan.dxf"), "{last}");
        // undo that one step: the scales are gone, the item stays
        assert_eq!(v.takeoff.tk.undo().as_deref(), Some(last.as_str()));
        assert_eq!(v.takeoff.tk.items().len(), 1, "the earlier item is not undone by the drawing's scale step");
    }

    #[test]
    fn several_pdfs_one_project_and_compare() {
        let blank =
            |grid: &str| cc_io_markup::pages::blank_pdf(Some(&serde_json::json!({ "paper": "letter", "grid": grid, "pages": 2 })), "", 0.0);
        let mut v = PdfView::open("a.pdf", &blank("square")).unwrap();
        v.set_zoom(1.0);
        v.add_file("b.pdf", &blank("none")).unwrap();
        assert_eq!(v.cur.id, "f2");
        assert_eq!(v.files().iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["f1", "f2"]);
        assert_eq!(v.sheet_key(), "f2:0");
        // TakeoffCraft knows both files and marks the open one's sheets
        assert_eq!(v.takeoff.tk.state["files"].as_array().map(Vec::len), Some(2));
        assert!(v.takeoff.sheet(0).starts_with(v.cur.hash()));
        // a rectangle on b, nothing on a: Save writes b only (the file with changes)
        v.tools.set_tool(&mut v.store, "f2:0", "rect");
        v.gesture_down([100.0, 100.0], [100.0, 100.0], false, false);
        v.tools.mv(&v.store, [200.0, 160.0], [200.0, 160.0], false);
        v.gesture_up([200.0, 160.0], [200.0, 160.0], false);
        let out = v.save_files(0.0).unwrap();
        assert_eq!(out.iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), ["b-marked.pdf"]);
        // the grid sheet against the plain one: only removed lines, clouded in one step
        v.compare_start("f1:0").unwrap();
        v.compare_mode("lines").unwrap();
        let d = v.cmp.vec.clone().unwrap();
        assert!(!d.removed.is_empty() && d.added.is_empty());
        let n0 = v.store.on_sheet("f2:0").len();
        v.compare_cloud().unwrap();
        assert!(v.store.on_sheet("f2:0").len() > n0);
        assert!(v.compare_start("f2:0").is_err(), "a sheet against itself");
        v.go_file("f1", 1);
        assert_eq!(v.sheet_key(), "f1:1");
    }

    #[test]
    fn render_scale_steps_and_caps() {
        assert_eq!(render_scale(1.0, 612.0, 792.0), 1.0);
        assert_eq!(render_scale(1.1, 612.0, 792.0), 2f64.sqrt());
        // a huge zoom on a long strip stops at the side cap
        let s = render_scale(40.0, 2000.0, 200.0);
        assert!((2000.0 * s - MAX_SIDE).abs() < 1e-6, "{s}");
        // on an A0 sheet at the renderer's pixel budget first (it refuses bigger rasters: "raster too large")
        let s = render_scale(40.0, 3370.0, 2384.0);
        assert!(3370.0 * s <= MAX_SIDE && (3370.0 * s).ceil() * (2384.0 * s).ceil() <= cc_takeoff::matcher::MAX_PIXELS as f64, "{s}");
    }

    fn sheet_rect() -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))
    }

    fn touch_ev(id: u64, phase: egui::TouchPhase, x: f32, y: f32) -> egui::Event {
        egui::Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(id), phase, pos: egui::pos2(x, y), force: None }
    }

    fn touch_view() -> (PdfView, egui::Context) {
        let blank = cc_io_markup::pages::blank_pdf(Some(&serde_json::json!({ "paper": "letter", "grid": "none", "pages": 1 })), "", 0.0);
        let mut v = PdfView::open("a.pdf", &blank).unwrap();
        v.set_zoom(1.0);
        v.clock = Some(1_791_806_400_000.0);
        (v, egui::Context::default())
    }

    /// One headless frame of the sheet view with the events egui-winit reports for a finger.
    fn run_show(v: &mut PdfView, ctx: &egui::Context, events: Vec<egui::Event>, time: f64) {
        let tok = crate::theme::Preset::Light;
        let tok = crate::theme::Tokens::preset(tok);
        let rect = sheet_rect();
        let raw = egui::RawInput { screen_rect: Some(rect), events, time: Some(time), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| v.show(ui, rect, &tok));
        out.textures_delta.clear();
    }

    fn pointer_button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
    }

    #[test]
    fn the_sheet_view_defers_a_touch_press_until_the_finger_lifts() {
        let (mut v, ctx) = touch_view();
        v.tools.set_tool(&mut v.store, "f1:0", "count");
        let pos = Pos2::new(100.0, 100.0);
        // prime egui's hit test with the frame before (the widget must exist to be hovered)
        run_show(&mut v, &ctx, vec![egui::Event::PointerMoved(pos)], 0.0);
        // a finger down: egui-winit reports the Touch and the pointer press it emulates for the first finger
        run_show(
            &mut v,
            &ctx,
            vec![touch_ev(1, egui::TouchPhase::Start, 100.0, 100.0), egui::Event::PointerMoved(pos), pointer_button(pos, true)],
            1.0,
        );
        assert!(v.store.on_sheet("f1:0").is_empty(), "the count waits for the lift");
        assert!(v.touch.touch_mode && v.tools.touch);
        // the lift: Touch End, the emulated release, and PointerGone
        run_show(
            &mut v,
            &ctx,
            vec![touch_ev(1, egui::TouchPhase::End, 100.0, 100.0), pointer_button(pos, false), egui::Event::PointerGone],
            1.1,
        );
        assert_eq!(v.store.on_sheet("f1:0").len(), 1, "the deferred tap pressed the count");
    }

    #[test]
    fn the_sheet_view_pinches_with_two_fingers_and_leaves_no_mark() {
        let (mut v, ctx) = touch_view();
        v.tools.set_tool(&mut v.store, "f1:0", "count");
        let p1 = Pos2::new(100.0, 200.0);
        run_show(&mut v, &ctx, vec![egui::Event::PointerMoved(p1)], 0.0);
        // the first finger on a press tool defers its press
        run_show(
            &mut v,
            &ctx,
            vec![touch_ev(1, egui::TouchPhase::Start, 100.0, 200.0), egui::Event::PointerMoved(p1), pointer_button(p1, true)],
            1.0,
        );
        assert!(v.touch.tap.is_some());
        // the second finger drops the deferred press and starts the pinch (no emulated pointer press for it)
        run_show(&mut v, &ctx, vec![touch_ev(2, egui::TouchPhase::Start, 200.0, 200.0)], 1.01);
        assert!(v.touch.tap.is_none() && v.touch.gesture.is_some());
        // spread: distance 100 → 200 (×2) about the new midpoint (200, 200), then pan by (+50, 0)
        run_show(&mut v, &ctx, vec![touch_ev(2, egui::TouchPhase::Move, 300.0, 200.0)], 1.02);
        assert!((v.zoom - 2.0).abs() < 1e-9, "zoom {}", v.zoom);
        assert!((v.pan.x - (-150.0)).abs() < 1e-3 && (v.pan.y - (-200.0)).abs() < 1e-3, "pan {:?}", v.pan);
        // the first finger lifts: ending, the emulated release is consumed
        run_show(
            &mut v,
            &ctx,
            vec![touch_ev(1, egui::TouchPhase::End, 100.0, 200.0), pointer_button(p1, false), egui::Event::PointerGone],
            1.03,
        );
        // the second lifts: the gesture is over
        run_show(&mut v, &ctx, vec![touch_ev(2, egui::TouchPhase::End, 300.0, 200.0)], 1.04);
        assert!(!v.touch.busy());
        assert!(v.store.on_sheet("f1:0").is_empty(), "the pinch left no mark");
    }

    #[test]
    fn a_finger_on_a_press_tool_places_its_mark_when_it_lifts() {
        let (mut v, ctx) = touch_view();
        v.tools.set_tool(&mut v.store, "f1:0", "count");
        // the finger goes down: the count waits for the lift (the first finger of a pinch leaves no mark)
        let c = v.touch_frame(&ctx, &[touch_ev(1, egui::TouchPhase::Start, 100.0, 100.0)], 10.0, false, sheet_rect());
        assert!(c.press, "the pointer press is consumed");
        assert!(v.store.on_sheet("f1:0").is_empty());
        assert!(v.touch.touch_mode && v.tools.touch, "touchMode is on");
        // its lift: the deferred tap presses at the finger's place
        let c = v.touch_frame(&ctx, &[touch_ev(1, egui::TouchPhase::End, 100.0, 100.0)], 10.1, false, sheet_rect());
        assert!(c.release);
        assert_eq!(v.store.on_sheet("f1:0").len(), 1);
        // a real mouse press on the stage turns touchMode off (the next frame's tools are mouse-sized again)
        let c = v.touch_frame(
            &ctx,
            &[egui::Event::PointerButton {
                pos: egui::pos2(200.0, 200.0),
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            11.0,
            false,
            sheet_rect(),
        );
        assert!(!c.press && !c.release && !c.mov);
        assert!(!v.touch.touch_mode && !v.tools.touch);
    }

    #[test]
    fn two_fingers_pinch_about_their_midpoint_and_the_first_leaves_no_mark() {
        let (mut v, ctx) = touch_view();
        v.tools.set_tool(&mut v.store, "f1:0", "count");
        // the first finger on a count tool defers its press
        let c = v.touch_frame(&ctx, &[touch_ev(1, egui::TouchPhase::Start, 100.0, 100.0)], 1.0, false, sheet_rect());
        assert!(c.press);
        // the second finger drops that press and starts the pinch
        let c = v.touch_frame(&ctx, &[touch_ev(2, egui::TouchPhase::Start, 200.0, 100.0)], 1.01, false, sheet_rect());
        assert!(c.press && v.touch.tap.is_none());
        assert!(v.touch.gesture.is_some());
        // spread them: distance 100 → 200 (f 2) about the new midpoint (200, 100), then pan by (+50, 0)
        let c = v.touch_frame(&ctx, &[touch_ev(2, egui::TouchPhase::Move, 300.0, 100.0)], 1.02, false, sheet_rect());
        assert!(c.mov);
        assert!((v.zoom - 2.0).abs() < 1e-9, "zoom {}", v.zoom);
        assert!((v.pan.x - (-150.0)).abs() < 1e-3 && (v.pan.y - (-100.0)).abs() < 1e-3, "pan {:?}", v.pan);
        // lifts are consumed while the gesture ends; nothing was drawn
        let c = v.touch_frame(&ctx, &[touch_ev(1, egui::TouchPhase::End, 100.0, 100.0)], 1.03, false, sheet_rect());
        assert!(c.release);
        let c = v.touch_frame(&ctx, &[touch_ev(2, egui::TouchPhase::End, 300.0, 100.0)], 1.04, false, sheet_rect());
        assert!(c.release);
        assert!(!v.touch.busy());
        assert!(v.store.on_sheet("f1:0").is_empty(), "the pinch left no mark");
    }

    #[test]
    fn a_held_finger_ends_an_outline_and_opens_a_text_for_editing() {
        let (mut v, ctx) = touch_view();
        // an outline under way (two corners): a long press finishes it (2 points: a polyline is enough)
        v.tools.set_tool(&mut v.store, "f1:0", "polyline");
        for (i, p) in [[100.0f32, 100.0f32], [200.0, 100.0]].into_iter().enumerate() {
            let t = 1.0 + 0.3 * i as f64;
            v.touch_frame(&ctx, &[touch_ev(1, egui::TouchPhase::Start, p[0], p[1])], t, false, sheet_rect());
            let c = v.touch_frame(&ctx, &[touch_ev(1, egui::TouchPhase::End, p[0], p[1])], t + 0.05, false, sheet_rect());
            assert!(c.release);
        }
        assert!(v.tools.pending_poly());
        v.touch_frame(&ctx, &[touch_ev(1, egui::TouchPhase::Start, 300.0, 150.0)], 2.0, false, sheet_rect());
        assert!(v.tools.pending_poly(), "the third press waits for its lift");
        // held still: 500 ms later the outline ends
        v.touch_frame(&ctx, &[], 2.6, false, sheet_rect());
        assert!(!v.tools.pending_poly());
        assert_eq!(v.store.on_sheet("f1:0").len(), 1);
        v.touch_frame(&ctx, &[touch_ev(1, egui::TouchPhase::End, 300.0, 150.0)], 2.7, false, sheet_rect());
        // a text markup with the Select tool: a held finger is the touch form of a double-click, it opens the editor
        v.tools.set_tool(&mut v.store, "f1:0", "select");
        let fields = serde_json::json!({"sheet": "f1:0", "type": "text", "rect": [100.0, 600.0, 200.0, 640.0], "text": "hello"});
        let fields = fields.as_object().cloned().unwrap_or_default();
        let id = v.store.change("add", |tx| Ok(tx.add_fields(&fields)?.id)).unwrap();
        let pt = v.screen_of([150.0, 620.0]);
        let c = v.touch_frame(&ctx, &[touch_ev(2, egui::TouchPhase::Start, pt[0] as f32, pt[1] as f32)], 3.0, false, sheet_rect());
        assert!(!c.press, "Select is not a press tool: the press runs through the pointer path");
        assert!(v.tools.editing.is_none());
        v.touch_frame(&ctx, &[], 3.6, false, sheet_rect());
        let ed = v.tools.editing.as_ref().expect("the long press opened the text");
        assert_eq!(ed.m.id, id);
        assert_eq!(v.tools.sel, vec![id]);
    }

    #[test]
    fn a_trackpad_swipe_pans_and_a_wheel_or_pinch_zooms_about_the_pointer() {
        let (mut v, _ctx) = touch_view();
        let hover = Some(Pos2::new(300.0, 200.0));
        let wheel = |unit, dx: f32, dy: f32, ctrl: bool| egui::Event::MouseWheel {
            unit,
            delta: Vec2::new(dx, dy),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers { ctrl, ..egui::Modifiers::NONE },
        };
        // a trackpad's two-finger swipe (small fractional deltas): the sheet follows the fingers, no zoom
        let ev = vec![wheel(egui::MouseWheelUnit::Point, 2.5, 30.25, false)];
        v.wheel_frame(hover, sheet_rect(), &ev, 1.0);
        assert_eq!(v.zoom, 1.0);
        assert_eq!((v.pan.x, v.pan.y), (2.5, 30.25));
        // a mouse wheel's line step: zooms in about the pointer (30/16 down... a line notch is ×16)
        let ev = vec![wheel(egui::MouseWheelUnit::Line, 0.0, 1.0, false)];
        v.wheel_frame(hover, sheet_rect(), &ev, 2.0);
        let f = (16.0 * 0.0018f64).exp();
        assert!((v.zoom - f).abs() < 1e-9, "zoom {} vs {f}", v.zoom);
        // zoom about the pointer keeps the point under it at the same place: pan = at - (at - pan) * k
        let at = Vec2::new(300.0, 200.0);
        let k = f as f32;
        assert!((v.pan.x - (at.x - (at.x - 2.5) * k)).abs() < 1e-3);
        assert!((v.pan.y - (at.y - (at.y - 30.25) * k)).abs() < 1e-3);
        // a ctrl wheel (a trackpad pinch): zooms by exp(0.01 * dy) relative to the DOM's sign
        let z = v.zoom;
        let ev = vec![wheel(egui::MouseWheelUnit::Point, 0.0, 2.0, true)];
        v.wheel_frame(hover, sheet_rect(), &ev, 3.0);
        assert!((v.zoom - z * (2.0 * 0.01f64).exp()).abs() < 1e-9, "zoom {}", v.zoom);
        // a wheel with the pointer off the sheet is not the stage's
        let z = v.zoom;
        v.wheel_frame(Some(Pos2::new(900.0, 700.0)), sheet_rect(), &[wheel(egui::MouseWheelUnit::Line, 0.0, 1.0, false)], 4.0);
        assert_eq!(v.zoom, z);
    }

    #[test]
    fn a_double_click_with_select_opens_the_markups_editor_like_the_long_press() {
        let (mut v, _ctx) = touch_view();
        let fields = serde_json::json!({"sheet": "f1:0", "type": "text", "rect": [100.0, 600.0, 200.0, 640.0], "text": "hello"});
        let fields = fields.as_object().cloned().unwrap_or_default();
        let id = v.store.change("add", |tx| Ok(tx.add_fields(&fields)?.id)).unwrap();
        let s = v.screen_of([150.0, 620.0]);
        let q = v.user_of(s);
        // the second press of a double-click (e.detail 2) on the text
        v.gesture_down(q, s, false, true);
        let ed = v.tools.editing.as_ref().expect("the double-click opened the text");
        assert_eq!(ed.m.id, id);
        assert_eq!(v.tools.sel, vec![id]);
        assert!(!v.tools.busy(), "the press's drag is dropped before editing");
        // a locked markup is not editable
        let locked =
            serde_json::json!({"sheet": "f1:0", "type": "text", "locked": true, "rect": [300.0, 600.0, 400.0, 640.0], "text": "no"});
        let locked = locked.as_object().cloned().unwrap_or_default();
        v.tools.editing = None;
        let _locked = v.store.change("add", |tx| Ok(tx.add_fields(&locked)?.id)).unwrap();
        let s = v.screen_of([350.0, 620.0]);
        let q = v.user_of(s);
        v.gesture_down(q, s, false, true);
        assert!(v.tools.editing.is_none(), "a locked markup does not open");
    }
}

/// `applyContrast`: the CSS contrast()/brightness() filter for the page texture (view only; saved files untouched).
fn apply_page_contrast(rgba: &mut [u8], name: &str) {
    let (c, b) = match name {
        "stronger" => (1.35, 0.92),
        "strongest" => (1.8, 0.8),
        _ => return,
    };
    for px in rgba.chunks_exact_mut(4) {
        for value in &mut px[0..3] {
            let v = f64::from(*value) / 255.0;
            let out = (((v - 0.5) * c + 0.5) * b).clamp(0.0, 1.0);
            *value = (out * 255.0).round() as u8;
        }
    }
}
