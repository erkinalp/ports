//! TakeoffCraft on the sheet view: a sheet scale (the 0.5 presets), items (count, linear, area), marks clicked on the
//! sheet, and the quantities and estimate cc-takeoff computes (model.js `quantities` / `estimate`, at parity). Every
//! edit goes through `Takeoff` (one undo step, the 0.5 labels and ids); marks are kept in PDF user space and the sheet
//! is known by its file's hash, as `sheetKey(hash, page)` in the JS.

use cc_takeoff::geom::P;
use cc_takeoff::i18n::{F, t, tf};
use cc_takeoff::jv;
use cc_takeoff::model::{QOpts, Takeoff, quantities, sheet_key};
use cc_takeoff::snap::SnapIndex;
use egui::{Color32, Pos2, RichText};
use serde_json::{Map, Value, json};

use crate::theme::Tokens;

/// Points a linear or area mark keeps at most while it is clicked (the model caps the file; this caps the gesture).
const MAX_PTS: usize = 10_000;

/// The autosave store: the desktop's folder under the user's data directory (a key-value driver per key file), or the
/// in-memory store where there is no storage driver yet.
fn autosave_store() -> Box<dyn cc_takeoff::autosave::Store> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let root = std::env::var_os("HOME")
            .map(|h| std::path::PathBuf::from(h).join(".local/share/cadcraft/autosave-takeoffcraft"))
            .unwrap_or_else(|| std::env::temp_dir().join("cadcraft-autosave-takeoffcraft"));
        let _ = std::fs::create_dir_all(&root);
        Box::new(cc_takeoff::autosave::KvStore::new(cc_takeoff::autosave::folder_kv(&root)))
    }
    #[cfg(target_arch = "wasm32")]
    {
        Box::new(cc_takeoff::autosave::MemoryStore::default())
    }
}

/// The takeoff of one open plan set.
pub struct TakeoffMode {
    pub tk: Takeoff,
    hash: String,
    /// the hashes of the PDFs open now (their sheets are titled as pdfset.js `sheetTitle` titles them)
    pub open_files: Vec<String>,
    /// the item new marks belong to
    pub item: Option<String>,
    /// the mark being clicked (linear / area / cut-out / circle centre), PDF user space; a point's `b` is the bulge of
    /// the arc that starts at it
    pub pts: Vec<P>,
    /// the estimate sign-off row/dialog state (`takeoffsignoff.rs`)
    pub signoff: crate::takeoffsignoff::SignoffUi,
    /// Settings › Units (`unit-prefs.js`): the on/starred lists and whether the dialog is open
    pub unit_prefs: cc_takeoff::unitprefs::UnitPrefs,
    pub units_open: bool,
    /// the Carbon dialog (`takeoffcarbon.rs`)
    pub carbon: crate::takeoffcarbon::CarbonUi,
    /// the temperature a bare item temperature is typed in (`tempMode`: degc | degf)
    pub temp_mode: String,
    /// the Supply dialog (`takeoffsupply.rs`)
    pub supply: crate::takeoffsupply::SupplyUi,
    /// the Tag schedule dialog (`takeofftagqty.rs`)
    pub tagqty: crate::takeofftagqty::TagQtyUi,
    /// the Quantities table's mode: "item" (the estimate) | "sheet" | "area" (`qty-ui.js`'s `app.qtyMode`)
    pub qty_mode: String,
    /// the CAD "Count from the drawing" dialog (`takeoffcad.rs`)
    pub cad: crate::takeoffcad::CadUi,
    /// "Pick lines" (`cad-geom-ui.js`): the sheet's measurable geometry and the picked ids
    pub geom: cc_takeoff::cad_ui::GeomTool,
    /// the open drawing's set and sheet index for the geometry pick tool (set by PdfView::sync_takeoff)
    pub geom_cad: Option<(Value, usize)>,
    /// the geometry window being dragged (primary press → release)
    pub geom_box: Option<([f64; 2], [f64; 2])>,
    /// the Path tool (`pick-ui.js`): the picked paths of the sheet's own linework (`pickpath`)
    pub path: cc_takeoff::pick_ui::PathTool,
    /// the open sheet's linework for drawing the Path tool's overlay (set by the view), and whether Shift is held
    pub path_ix: Option<std::sync::Arc<SnapIndex>>,
    pub path_shift: bool,
    /// `takeoff.quantities pick`: the quantities-file button asked for the host file picker
    pub want_quantities_pick: bool,
    /// the takeoff's autosave document (`takeoffcraft.js`: `autosave.doc({ id, name, journal })`) and its store
    pub autosave: Option<cc_takeoff::autosave::TakeoffDoc>,
    pub autosave_store: Option<Box<dyn cc_takeoff::autosave::Store>>,
    /// the "Recover your work?" dialog: the copies offered and whether the store was looked at
    pub recovery: Option<cc_takeoff::autosave::Recovery>,
    pub recovery_checked: bool,
    /// arc mode (R), the pending point on the curve of the 3-Point arc being clicked, the chosen method (the ten
    /// `cc_markup::arc_tool` methods for runs / areas / cut-outs), the inputs given to it so far (sheet points or
    /// numbers) and the handedness of the view's user space (+1 / -1)
    pub arc: bool,
    pub mid: Option<P>,
    pub arc_method: String,
    pub arc_got: Vec<Value>,
    pub arc_sign: f64,
    /// where the last click of the draft landed (a double-click's second press adds no point)
    pub last_click: Option<P>,
    /// the pointer on the sheet (PDF user space): the rubber band, the paste preview
    pub cursor: Option<[f64; 2]>,
    /// the other selected marks (Shift+click, Select all), in the order they joined; `sel` is the main one
    pub sel_more: Vec<String>,
    /// a corner (or an arc's middle) of the selected mark being dragged
    pub drag: Option<crate::takeoffedit::Drag>,
    /// this window's clipboard (the clip clipboard.js reads back from what it wrote) and the marks on the pointer
    /// waiting for a click
    pub clip: Option<Value>,
    pub paste: Option<(Value, &'static str)>,
    /// each sheet's view box and UserUnit (what a copy records and a paste in place checks)
    pub page_info: std::collections::HashMap<String, ([f64; 4], f64)>,
    /// the selected markup (note, cloud, highlight), the first corner of a cloud / highlight, a markup waiting for its
    /// text (the ask dialog: kind, sheet, points, the text typed) and the "open only" filter of the Markups list
    pub sel_note: Option<String>,
    pub note_start: Option<P>,
    pub note_ask: Option<crate::takeoffnotes::NoteAsk>,
    pub notes_open_only: bool,
    /// the New typical group window: the marks, the name and repeat typed
    pub group_ask: Option<crate::takeoffnotes::GroupAsk>,
    /// the revision overlay (Compare): the older sheet over this one, its alignment and the changes found
    pub cmp: Option<crate::takeoffrev::Cmp>,
    /// the sheet on screen (the view sets it) and a sheet the view should go to (a markup or a group elsewhere)
    pub cur_sheet: String,
    pub goto: Option<String>,
    /// the 3D button was pressed (the view opens it: it owns the sheets)
    pub want_3d: bool,
    pub message: String,
    /// in a Studio Live session (takeofflive.rs): Undo / Redo are the person's own steps there, asked for through
    /// `live_req` (Some(redo))
    pub live_on: bool,
    pub live_req: Option<bool>,
    /// while live: the session's Undo / Redo can act (set each frame), and the Live button was pressed
    pub live_can: (bool, bool),
    pub want_live: bool,
    /// the name and type the "Add item" row uses
    new_name: String,
    new_type: String,
    /// an export the panel asked for ("xlsx", "csv", "pdf", "project"): the host writes it (it owns saving)
    pub export: Option<&'static str>,
    /// Auto count: the tool is on (a drag boxes a symbol), search at any angle, the box being dragged, the matches
    pub ac_tool: bool,
    pub ac_any: bool,
    pub ac_box: Option<([f64; 2], [f64; 2])>,
    pub ac: Option<crate::autocount::AutoCount>,
    /// a search running on its own thread (desktop): its result arrives here
    #[cfg(not(target_arch = "wasm32"))]
    pub ac_job: Option<std::sync::mpsc::Receiver<Result<crate::autocount::AutoCount, String>>>,
    /// Count everything (countall-ui.js): the tool is on (a drag boxes a legend), the box being dragged, the session
    /// (the legend read, the run, the finds), whether the view should start its search next frame, and the running
    /// search's messages (desktop)
    pub ca_tool: bool,
    pub ca_box: Option<([f64; 2], [f64; 2])>,
    pub ca: Option<crate::countall_ui::CountAllUi>,
    pub ca_start: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub ca_job: Option<crate::countall_ui::Job>,
    /// the tool: "draw" (marks of the current item), "select" (pick a mark), "cutout" (a hole in the selected area)
    pub tool: &'static str,
    /// the selected mark
    pub sel: Option<String>,
    /// deduct mode (T2) and the segments of the run being clicked that are deducts
    pub deduct: bool,
    pub ded: std::collections::BTreeSet<usize>,
    /// the bid area new marks go in
    pub cur_area: Option<String>,
    /// PDF units per screen pixel (set by the view each frame): pick and close distances, as the JS's `1 / view.z`
    pub px: f64,
    /// text fields being typed in: key → (the model's value when typing began, the text)
    pub edits: std::collections::HashMap<String, (String, String)>,
    /// the New bid area window (its name field) and the Manage bid areas window
    pub area_dialog: Option<String>,
    /// snapping to the drawing's linework, 45° and the typed entry (takeoffsnap.rs)
    pub snap: crate::takeoffsnap::SnapState,
    pub manage_areas: bool,
    pub new_area: String,
    /// Bid packages, leveling and the send-for-bids dialog (takeoffbids.rs): the bids UI state, whether the leveling
    /// window is open and its message line.
    pub bids: cc_takeoff::bids_ui::BidsUi,
    pub bids_level: bool,
    pub bids_msg: String,
    /// The assistant's price memory (`prices-ui.js`'s store; kept in this window, never in the takeoff's file)
    pub prices: Value,
    /// the Prices dialog (`prices-ui.js`, `pricesui.rs`)
    pub prices_ui: crate::pricesui::PricesUi,
    /// where the price memory is kept between runs (the page's `localStorage` `takeoffcraft.prices`; desktop: the
    /// config folder's shared store). None = the in-window memory only.
    pub prices_store: Option<crate::SharedStore>,
    /// What TakeoffCraft learned (learn-ui.js): the Learned dialog, the offer bar and its ask dialogs
    pub learn: crate::takeofflearn::LearnUi,
}

impl std::fmt::Debug for TakeoffMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TakeoffMode").field("items", &self.tk.items().len()).field("marks", &self.tk.marks().len()).finish()
    }
}

/// A point as the model keeps it: `{x, y}`, with `b` when the segment starting at it is an arc.
pub(crate) fn pt_json(p: &P) -> Value {
    if p.has_b() { json!({ "x": p.x, "y": p.y, "b": p.b }) } else { json!({ "x": p.x, "y": p.y }) }
}

/// `ftIn(ft)` of takeoffcraft.js (sixteenths).
pub(crate) fn ft_in(ft: f64) -> String {
    cc_takeoff::units::format_ft_in(ft, 16.0)
}

fn obj(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(o) => o,
        _ => Map::new(),
    }
}

/// A number as the panel shows it (two decimals, no trailing zeros).
fn qty(x: f64) -> String {
    if !x.is_finite() {
        return "—".into();
    }
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A symbol's ink as a small picture in the Count everything panel (countall-ui.js `thumb`): the template's darkness
/// drawn in the text colour, fitted in a 28 px square.
pub(crate) fn ca_thumb(ui: &mut egui::Ui, t: &Tokens, tpl: &Value) {
    let w = tpl.get("w").and_then(Value::as_u64).unwrap_or(0) as usize;
    let h = tpl.get("h").and_then(Value::as_u64).unwrap_or(0) as usize;
    let data = tpl.get("data").and_then(Value::as_array).cloned().unwrap_or_default();
    let side = 28.0f32;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 2.0, t.panel_darker);
    if w == 0 || h == 0 {
        return;
    }
    #[allow(clippy::cast_precision_loss)]
    let scale = (side / w as f32).min(side / h as f32);
    #[allow(clippy::cast_precision_loss)]
    let (ox, oy) = ((side - w as f32 * scale) / 2.0, (side - h as f32 * scale) / 2.0);
    let col = t.text;
    for y in 0..h {
        for x in 0..w {
            let v = data.get(y * w + x).and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 1.0) as f32;
            if v <= 0.0 {
                continue;
            }
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (x, y, a) = (x as f32, y as f32, (v * 255.0) as u8);
            let min = rect.min + egui::vec2(ox + x * scale, oy + y * scale);
            let r = egui::Rect::from_min_size(min, egui::vec2(scale, scale));
            p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a));
        }
    }
}

/// ui-util.js `safeName`: path and control characters become spaces, runs of space one, at most 120 characters.
pub(crate) fn safe_name(s: &str) -> String {
    let mapped: String =
        s.chars().map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c < ' ' { ' ' } else { c }).collect();
    let joined = mapped.split_whitespace().collect::<Vec<_>>().join(" ");
    // .slice(0, 120) counts UTF-16 units; cut at a char boundary at or under that
    let mut units = 0usize;
    let cut: String = joined
        .chars()
        .take_while(|c| {
            units = units.saturating_add(c.len_utf16());
            units <= 120
        })
        .collect();
    if cut.is_empty() { "Takeoff".into() } else { cut }
}

/// The name without a trailing ".pdf" (any case), as `name.replace(/\.pdf$/i, '')`.
fn strip_pdf(n: &str) -> &str {
    match n.len().checked_sub(4).and_then(|i| n.get(i..).map(|tail| (i, tail))) {
        Some((i, tail)) if tail.eq_ignore_ascii_case(".pdf") => n.get(..i).unwrap_or(n),
        _ => n,
    }
}

/// `new Date(ms).toISOString()`.
fn iso_time(ms: f64) -> String {
    let s = cc_io_takeoff::xlsx::Stamp::from_ms(ms);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z", s.year, s.month, s.day, s.hour, s.min, s.sec, s.ms)
}

impl TakeoffMode {
    /// `tempMode()`: the bare temperature unit (`degc`/`degf`), with `follow` reading the temperature unit's star.
    pub fn temp_bare(&self) -> String {
        match self.temp_mode.as_str() {
            "degc" | "degf" => self.temp_mode.clone(),
            _ => match self.unit_prefs.star_of("temperature").as_deref() {
                Some("degf") => "degf".into(),
                _ => "degc".into(),
            },
        }
    }

    /// A new takeoff of the file whose SHA-256 is `hash`.
    pub fn new(hash: &str) -> TakeoffMode {
        let mut m = TakeoffMode {
            tk: Takeoff::default(),
            hash: hash.to_string(),
            open_files: Vec::new(),
            item: None,
            pts: Vec::new(),
            arc: false,
            mid: None,
            signoff: crate::takeoffsignoff::SignoffUi::default(),
            unit_prefs: cc_takeoff::unitprefs::UnitPrefs::default(),
            units_open: false,
            carbon: crate::takeoffcarbon::CarbonUi::default(),
            temp_mode: "degc".into(),
            supply: crate::takeoffsupply::SupplyUi::default(),
            tagqty: crate::takeofftagqty::TagQtyUi::default(),
            qty_mode: "item".into(),
            cad: crate::takeoffcad::CadUi::default(),
            geom: cc_takeoff::cad_ui::GeomTool::default(),
            geom_cad: None,
            geom_box: None,
            path: cc_takeoff::pick_ui::PathTool::new(),
            path_ix: None,
            path_shift: false,
            want_quantities_pick: false,
            autosave: None,
            autosave_store: None,
            recovery: None,
            recovery_checked: false,
            arc_method: "3P".into(),
            arc_got: Vec::new(),
            arc_sign: 1.0,
            last_click: None,
            cursor: None,
            sel_more: Vec::new(),
            drag: None,
            clip: None,
            paste: None,
            page_info: std::collections::HashMap::new(),
            sel_note: None,
            note_start: None,
            note_ask: None,
            notes_open_only: false,
            group_ask: None,
            cmp: None,
            cur_sheet: String::new(),
            goto: None,
            want_3d: false,
            message: String::new(),
            live_on: false,
            live_req: None,
            live_can: (false, false),
            want_live: false,
            new_name: String::new(),
            new_type: "count".into(),
            export: None,
            ac_tool: false,
            ac_any: false,
            ac_box: None,
            ac: None,
            #[cfg(not(target_arch = "wasm32"))]
            ac_job: None,
            ca_tool: false,
            ca_box: None,
            ca: None,
            ca_start: false,
            #[cfg(not(target_arch = "wasm32"))]
            ca_job: None,
            tool: "draw",
            sel: None,
            deduct: false,
            ded: std::collections::BTreeSet::new(),
            cur_area: None,
            px: 1.0,
            edits: std::collections::HashMap::new(),
            area_dialog: None,
            snap: crate::takeoffsnap::SnapState::default(),
            manage_areas: false,
            new_area: String::new(),
            bids: cc_takeoff::bids_ui::BidsUi::new(cc_clock::Zone::System, "en-US"),
            bids_level: false,
            bids_msg: String::new(),
            prices: cc_takeoff::prices::empty_store(),
            prices_ui: crate::pricesui::PricesUi::default(),
            prices_store: None,
            learn: crate::takeofflearn::LearnUi::default(),
        };
        // every takeoff carries a learn section (not an undo step, like opening a PDF)
        m.learn_ensure();
        m
    }

    /// A PDF joins the project's file list (not an undo step, as in the JS): its name labels its sheets.
    pub fn add_file(&mut self, hash: &str, name: &str, size: usize, pages: usize) {
        let f = obj(json!({ "hash": hash, "name": name, "size": size, "pages": pages }));
        self.tk.add_file(&f);
    }

    /// The file whose sheets the view shows now (its marks are "<hash>:<page>").
    pub fn set_file(&mut self, hash: &str) {
        self.hash = hash.to_string();
        self.pts.clear();
        self.ded.clear();
        self.ac = None;
        self.ac_box = None;
        self.ca_box = None;
    }

    /// Whether any mark is on one of the file's sheets.
    pub fn has_marks(&self, hash: &str) -> bool {
        let p = format!("{hash}:");
        self.tk.marks().iter().any(|m| m.get("sheet").and_then(Value::as_str).is_some_and(|s| s.starts_with(&p)))
    }

    /// `sheetLabel(key)`: an open PDF's sheet by pdfset.js `sheetTitle` ("<file>, page <n>", English in every language
    /// as 0.5 writes it), a sheet whose PDF is not open by the catalog's `sheet.page`.
    pub(crate) fn sheet_label(&self, key: &str) -> String {
        let (hash, idx) = key.split_once(':').unwrap_or((key, "0"));
        let file = self
            .tk
            .state
            .get("files")
            .and_then(Value::as_array)
            .and_then(|fs| fs.iter().find(|f| f.get("hash").and_then(Value::as_str) == Some(hash)))
            .and_then(|f| f.get("name").and_then(Value::as_str))
            .map_or_else(|| t("sheet.unknown"), |n| strip_pdf(n).to_string());
        let n = idx.parse::<f64>().map_or(1.0, |i| i + 1.0);
        if hash == self.hash || self.open_files.iter().any(|h| h == hash) {
            return format!("{file}, page {}", cc_takeoff::jv::num_str(n));
        }
        tf("sheet.page", &[("file", F::S(file)), ("n", F::N(n))])
    }

    /// One of the 0.5 exports, named as takeoffcraft.js names it: the estimate as XLSX or CSV (with a BOM), the PDF
    /// with the takeoff drawn in ("<pdf> (takeoff).pdf"), or the project ("<name>.takeoff.json", indent 1).
    /// `now_ms` dates the workbook (created in UTC, its zip entries on `zone`'s wall clock) and the project's savedAt.
    /// `pageSizeRows()`: every open PDF page's size for the workbook's "Page sizes" sheet.
    pub fn page_size_rows(&self) -> Vec<Value> {
        let mut keys: Vec<&String> = self.page_info.keys().collect();
        keys.sort();
        let mut sheets = Vec::new();
        for k in keys {
            let Some((view, uu)) = self.page_info.get(k) else { continue };
            let w = (view[2] - view[0]).abs();
            let h = (view[3] - view[1]).abs();
            let info = cc_takeoff::pagesize::page_size(w, h, if *uu > 0.0 { *uu } else { 1.0 }, cc_takeoff::pagesize::DEFAULT_TOL_MM);
            let (hash, idx) = k.split_once(':').unwrap_or((k.as_str(), "0"));
            let file = self
                .tk
                .state
                .get("files")
                .and_then(Value::as_array)
                .and_then(|fs| fs.iter().find(|f| f.get("hash").and_then(Value::as_str) == Some(hash)))
                .and_then(|f| f.get("name").and_then(Value::as_str))
                .map_or_else(String::new, str::to_string);
            let page = idx.parse::<f64>().map_or(1.0, |i| i + 1.0) as i64;
            sheets.push(cc_takeoff::pagesize::SizeSheet { key: k.clone(), title: self.sheet_label(k), file, page, info });
        }
        cc_takeoff::pagesize::page_size_rows(&sheets)
    }

    pub fn export_file(
        &self,
        kind: &str,
        hash: &str,
        pdf: &[u8],
        pdf_name: &str,
        now_ms: f64,
        zone: cc_clock::Zone,
    ) -> Result<(String, Vec<u8>), String> {
        let name = safe_name(self.tk.state.get("name").and_then(Value::as_str).unwrap_or(""));
        let has_items = !self.tk.items().is_empty();
        match kind {
            "xlsx" | "csv" if !has_items => Err(t("export.empty")),
            "xlsx" => {
                let label = |k: &str| self.sheet_label(k);
                let stamp = cc_io_takeoff::xlsx::Stamp::from_ms(now_ms);
                let local = cc_io_takeoff::xlsx::Stamp::local(now_ms, zone);
                Ok((
                    format!("{name}.xlsx"),
                    cc_io_takeoff::export::estimate_xlsx_with_page_sizes(
                        &self.tk.state,
                        &label,
                        true,
                        &stamp,
                        &local,
                        &self.page_size_rows(),
                    ),
                ))
            }
            "csv" => {
                // exportCsv: the estimate without bid alternates (baseEstimate), as the JS writes it
                let e = cc_takeoff::model::base_estimate(&self.tk.state);
                let csv = cc_io_takeoff::export::estimate_csv(&self.tk.state, &e);
                Ok((format!("{name}.csv"), format!("\u{feff}{csv}").into_bytes()))
            }
            "pdf" => {
                let out = cc_io_takeoff::pdfmarks::pdf_with_marks(pdf, hash, &self.tk.state, true)?; // exportPdf: with the legend (the default)
                if out.marks == 0 {
                    return Err(t("export.pdf.none"));
                }
                Ok((format!("{} (takeoff).pdf", safe_name(strip_pdf(pdf_name))), out.bytes))
            }
            "project" => {
                let saved_at = iso_time(now_ms);
                let text = cc_takeoff::jv::stringify_indent(&self.tk.to_json(&saved_at), 1);
                Ok((format!("{name}.takeoff.json"), text.into_bytes()))
            }
            _ => Err(format!("takeoff export: unknown kind {kind} (xlsx, csv, pdf, project)")),
        }
    }

    /// The key marks of page `page` carry.
    pub fn sheet(&self, page: usize) -> String {
        sheet_key(&self.hash, page as f64)
    }

    pub(crate) fn item_type(&self) -> Option<String> {
        let it = self.tk.item(self.item.as_deref()?)?;
        it.get("type").and_then(Value::as_str).map(str::to_string)
    }

    /// The scale of a sheet in real feet per PDF unit, if set.
    pub fn ft_per_unit(&self, sheet: &str) -> Option<f64> {
        self.tk.scale_of(sheet).and_then(|s| s.get("ftPerUnit")).and_then(Value::as_f64).filter(|x| *x > 0.0)
    }

    /// Set a sheet's scale from a preset (one undo step).
    pub fn set_preset(&mut self, sheet: &str, key: &str, user_unit: f64) {
        let Some(p) = cc_takeoff::units::preset(key) else { return };
        match cc_takeoff::units::preset_ft_per_unit(key, user_unit) {
            Ok(fpu) => {
                let sc = json!({ "method": "preset", "ftPerUnit": fpu, "preset": key, "label": p.label, "cal": null });
                let label = tf("sheetbar.scale", &[("scale", F::S(p.label.to_string()))]);
                if let Err(e) = self.tk.set_scale(sheet, &sc, Some(&label)) {
                    self.message = e;
                } else {
                    self.message = tf("scale.set", &[("scale", F::S(p.label.to_string()))]);
                }
            }
            Err(e) => self.message = e,
        }
    }

    /// The takeoff's autosave (`takeoffcraft.js`: `autosave.doc({ id: 'takeoff', name, journal })` over `objectJournal`,
    /// with `model.on(() => adoc.changed())`): while the takeoff differs from the journal's last state the document is
    /// dirty; the wait is two seconds after the edits stop, at most thirty between the first unsaved change and its
    /// copy, and the copy is written when it is due. The desktop writes to the autosave folder under the user's data
    /// directory; without a storage driver (the web until its crate exists) the copy is in memory. `files` are the open
    /// PDFs (name, bytes) for `takeoff_meta`.
    pub fn autosave_tick(&mut self, now: f64, files: &[(String, f64)]) {
        let name = self.tk.state.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let meta = cc_takeoff::autosave::takeoff_meta(&name, files);
        if self.autosave.is_none() {
            let mut h = cc_takeoff::history::ChunkHistory::new(serde_json::json!({"autoArrays": "id"}), 200, 96e6, 20);
            h.reset(&self.tk.state);
            let j = cc_takeoff::journal::ChunkJournal::new(h, Some(meta.clone()));
            self.autosave = Some(cc_takeoff::autosave::TakeoffDoc::new(
                "takeoffcraft",
                &format!("{:x}", now as u64),
                "takeoff",
                &name,
                j,
                Some(meta.clone()),
            ));
            self.autosave_store = Some(crate::takeofftools::autosave_store());
        }
        let Some(doc) = self.autosave.as_mut() else { return };
        doc.meta = Some(meta);
        doc.rename(&name);
        // this session is alive: a heartbeat (another window's or the next start's offer skips it while it beats)
        if let Some(store) = self.autosave_store.as_deref_mut() {
            store.put_beat("takeoffcraft", &doc.session.clone(), now);
        }
        if doc.journal.h.sync(&self.tk.state, false, None) {
            let _ = doc.changed(now, 2000.0, 30000.0);
        }
        if doc.state.dirty
            && doc.state.wait(now, 2000.0, 30000.0) <= 0.0
            && let Some(store) = self.autosave_store.as_deref_mut()
        {
            let generation = format!("{:x}", (now as u64) & 0xffff_ffff);
            let _ = doc.save(store, now, &generation);
        }
        // the copies another session left are offered once, when the store first exists
        if !self.recovery_checked && self.autosave_store.is_some() {
            self.autosave_offer(now);
        }
    }

    /// The gap tolerance for the status words: the sheet's units from the scale when it has one, else points.
    fn gap_text(&self) -> String {
        match self.ft_per_unit(&self.cur_sheet) {
            Some(fpu) => cc_takeoff::units::format_ft_in(self.path.gap * fpu, 16.0),
            None => format!("{} pt", cc_takeoff::units::fixed(self.path.gap, 2)),
        }
    }

    /// `pickClick`: a click on the sheet's own linework — the whole connected path of a line, or the loops around a
    /// point — with Shift adding; the pick report goes to the status line.
    pub fn path_click(&mut self, ix: &SnapIndex, sheet: &str, p: P, tol: f64, shift: bool) {
        use cc_takeoff::pick_ui::PickOutcome;
        match self.path.click(ix, sheet, p, tol, shift) {
            PickOutcome::Added | PickOutcome::Replaced => self.path_report(ix),
            PickOutcome::None => self.message = tf("sx.su880.none", &[("gap", F::S(self.gap_text()))]),
            PickOutcome::NoLoop => self.message = tf("sx.su880.noloop", &[("gap", F::S(self.gap_text()))]),
        }
    }

    /// `pickReport`: the lengths and areas of what is picked, the tolerance and the gaps bridged.
    pub fn path_report(&mut self, ix: &SnapIndex) {
        let Some(fpu) = self.ft_per_unit(&self.cur_sheet) else { return };
        let staged = self.path.staged.clone();
        if staged.is_empty() {
            return;
        }
        let tol = tf("sx.su880.tol", &[("gap", F::S(self.gap_text()))]);
        let seg = |n: usize| tf("sx.su880.seg", &[("n", F::N(n as f64))]);
        let bridged = |e: &cc_takeoff::pick_ui::Staged| -> String {
            if e.path.gaps.is_empty() {
                String::new()
            } else {
                format!(" {}", tf("sx.su880.bridged", &[("n", F::N(e.path.gaps.len() as f64))]))
            }
        };
        if staged.len() == 1 {
            let e = staged.first().cloned().unwrap_or_else(|| staged[0].clone());
            let segs = seg(e.path.segs.len());
            let len = cc_takeoff::units::format_ft_in(cc_takeoff::pickpath::path_length(&e.path, ix) * fpu, 16.0);
            self.message = if e.kind == "loop" {
                let area = format!("{} SF", cc_takeoff::units::fixed(cc_takeoff::pickpath::path_area(&e.path, ix) * fpu * fpu, 2));
                tf(
                    "sx.su880.measure.area.u",
                    &[("area", F::S(area)), ("len", F::S(len)), ("segs", F::S(segs)), ("tol", F::S(tol)), ("bridged", F::S(bridged(&e)))],
                )
            } else {
                tf(
                    if e.path.closed { "sx.su880.measure.closed" } else { "sx.su880.measure.line" },
                    &[("segs", F::S(segs)), ("len", F::S(len)), ("tol", F::S(tol)), ("bridged", F::S(bridged(&e)))],
                )
            };
        } else {
            let mut len = 0.0f64;
            let mut area = 0.0f64;
            for e in &staged {
                if e.kind == "loop" {
                    area += cc_takeoff::pickpath::path_area(&e.path, ix) * fpu * fpu;
                } else {
                    len += cc_takeoff::pickpath::path_length(&e.path, ix) * fpu;
                }
            }
            self.message = tf(
                "sx.su880.measure.many.u",
                &[
                    ("n", F::N(staged.len() as f64)),
                    ("len", F::S(cc_takeoff::units::format_ft_in(len, 16.0))),
                    ("area", F::S(format!("{} SF", cc_takeoff::units::fixed(area, 2)))),
                    ("tol", F::S(tol)),
                ],
            );
        }
    }

    /// `pickHover(p)`: the candidates under the pointer; with nothing staged the hover words go to the status line.
    pub fn path_hover(&mut self, ix: &SnapIndex, p: P, tol: f64) {
        self.path.hover_at(ix, p, tol);
        if !self.path.staged.is_empty() || self.path.hover.is_empty() {
            return;
        }
        let Some(fpu) = self.ft_per_unit(&self.cur_sheet) else { return };
        let i = self.path.hi.min(self.path.hover.len().saturating_sub(1));
        let Some(c) = self.path.hover.get(i).cloned() else { return };
        self.message = tf(
            "sx.su880.measure.hover",
            &[
                ("segs", F::S(tf("sx.su880.seg", &[("n", F::N(c.segs.len() as f64))]))),
                ("len", F::S(cc_takeoff::units::format_ft_in(cc_takeoff::pickpath::path_length(&c, ix) * fpu, 16.0))),
                ("i", F::N((i + 1) as f64)),
                ("n", F::N(self.path.hover.len() as f64)),
                ("tol", F::S(tf("sx.su880.tol", &[("gap", F::S(self.gap_text()))]))),
            ],
        );
    }

    /// `pickTrim` (Backspace / Ctrl+Z): the last segment off the last pick.
    pub fn path_trim(&mut self, ix: &SnapIndex) {
        if self.path.trim(ix) {
            self.message = t("sx.su880.trim");
            if !self.path.staged.is_empty() {
                self.path_report(ix);
            }
        }
    }

    /// `pickCycle` (Tab): the candidates under the pointer, else the alternatives of the last pick.
    pub fn path_cycle(&mut self) {
        if let Some((i, n)) = self.path.cycle() {
            let key = if self.path.hover.len() > 1 { "sx.su880.cycle" } else { "sx.su880.cycle.loop" };
            self.message = tf(key, &[("i", F::N((i + 1) as f64)), ("n", F::N(n as f64))]);
        }
    }

    /// `pickGapStep([ ])`: the tolerance steps and the staged picks re-join at it.
    pub fn path_step_gap(&mut self, ix: &SnapIndex, dir: f64) {
        let staged = !self.path.staged.is_empty();
        self.path.step_gap(ix, dir);
        if staged {
            self.path_report(ix);
        }
        self.message = tf("sx.su880.tol.set", &[("gap", F::S(self.gap_text())), ("pt", F::S(cc_takeoff::units::fixed(self.path.gap, 2)))]);
    }

    /// `pickClearStaged` (Esc): the staged picks go (the selection is left alone).
    pub fn path_clear(&mut self) {
        self.path.clear_staged();
        self.message = t("sx.su880.cleared");
    }

    /// `pickCommit` (Enter): the staged lines become marks of a linear item and the loops outlines of an area item
    /// (`ensure_kind` picks the active or newest one), one undo step each; the staged picks go and the count is back.
    pub fn path_commit(&mut self, sheet: &str, ix: &SnapIndex) -> Result<usize, String> {
        let staged = self.path.staged.clone();
        if staged.is_empty() {
            return Ok(0);
        }
        if self.ft_per_unit(sheet).is_none() {
            self.message = t("tool.err.noscale.measure");
            return Err(self.message.clone());
        }
        let mut n = 0usize;
        for (kind, item_type, label_key) in [("line", "linear", "sx.su880.undo.linear"), ("loop", "area", "sx.su880.undo.area")] {
            let marks: Vec<Value> = staged
                .iter()
                .filter(|e| e.kind == kind)
                .map(|e| {
                    let pts = cc_takeoff::pickpath::path_points(&e.path, ix);
                    let mut list: Vec<Value> = pts.iter().map(|p| json!({ "x": p.x, "y": p.y })).collect();
                    if kind == "line"
                        && e.path.closed
                        && let Some(first) = list.first().cloned()
                    {
                        list.push(first);
                    }
                    json!({ "sheet": sheet, "pts": list })
                })
                .collect();
            if marks.is_empty() {
                continue;
            }
            if !self.ensure_kind(item_type) {
                return Err(self.message.clone());
            }
            let Some(item) = self.item.clone() else { return Err(t("tool.err.item")) };
            match self.tk.add_marks(&item, &marks, Some(&t(label_key)), Some(item_type)) {
                Ok(ids) => n += ids.len(),
                Err(e) => return Err(e),
            }
        }
        self.path.clear_staged();
        Ok(n)
    }

    /// Add an item (count, linear or area) and make it the current one.
    pub fn add_item(&mut self, name: &str, ty: &str) -> Option<String> {
        let f = obj(json!({ "name": name, "type": ty }));
        match self.tk.add_item(&f) {
            Ok(Some(id)) => {
                self.item = Some(id.clone());
                self.message = tf(&format!("item.ready.{ty}"), &[("item", F::S(name.to_string()))]);
                Some(id)
            }
            Ok(None) => None,
            Err(e) => {
                self.message = e;
                None
            }
        }
    }

    /// `geomWindow(a, b, additive)`: the picked objects inside the window join the geometry pick.
    pub fn geom_window(&mut self, sheet: &str, a: [f64; 2], b: [f64; 2], additive: bool) {
        if self.tool != "cadgeom" {
            return;
        }
        if let Some((set, idx)) = self.geom_cad.clone() {
            self.geom.refresh(&set, idx, sheet);
            self.geom.window(&json!({ "x": a[0], "y": a[1] }), &json!({ "x": b[0], "y": b[1] }), additive);
        }
    }

    /// `addGeometry()`: the picked objects as marks of the active item (one undo step), with the measured total in the
    /// status line; the first new mark is selected and the pick is cleared.
    pub fn add_geometry(&mut self, sheet: &str) {
        use cc_takeoff::cad_ui::GeomTool;
        let Some(item_id) = self.item.clone() else {
            self.message = t("cad.geom.item");
            return;
        };
        let Some(it) = self.tk.item(&item_id).cloned() else {
            self.message = t("cad.geom.item");
            return;
        };
        let Some(kind) = GeomTool::kind_of(Some(&it)) else {
            self.message = t("cad.geom.item");
            return;
        };
        let Some(fpu) = self.ft_per_unit(sheet) else {
            self.message = t("tool.err.noscale.measure");
            return;
        };
        let r = self.geom.marks(kind);
        let list_n = jv::arr(r.get("list")).map_or(0, Vec::len);
        if list_n == 0 {
            self.message = t(if kind == "area" { "cad.geom.none.area" } else { "cad.geom.none.linear" });
            return;
        }
        let name = jv::str(it.get("name")).unwrap_or("").to_string();
        let label = tf("cad.geom.undo", &[("n", F::N(list_n as f64)), ("item", F::S(name.clone()))]);
        let area = self.cur_area.clone().filter(|a| self.tk.area(a).is_some());
        match self.geom.add_marks(&mut self.tk, sheet, &item_id, kind, &label, area.as_deref()) {
            Ok(ids) if !ids.is_empty() => {
                let mut qty = 0.0f64;
                for id in &ids {
                    if let Some(m) = self.tk.mark(id).cloned()
                        && let Some(ms) = cc_takeoff::model::measure_mark(&m, fpu, Some(&it))
                    {
                        match ms {
                            cc_takeoff::model::Measure::Area { area_sqft, .. } if kind == "area" => qty += area_sqft,
                            cc_takeoff::model::Measure::Linear { length_ft, .. } if kind == "linear" => qty += length_ft,
                            _ => {}
                        }
                    }
                }
                let qty_text = if kind == "area" {
                    format!("{} sq ft", cc_takeoff::units::fixed(qty, 2))
                } else {
                    cc_takeoff::units::format_ft_in(qty, 16.0)
                };
                let approx = jv::num(r.get("approx")).unwrap_or(0.0);
                let mut msg = tf("cad.geom.done", &[("n", F::N(ids.len() as f64)), ("item", F::S(name)), ("qty", F::S(qty_text))]);
                if approx > 0.0 {
                    msg.push(' ');
                    msg.push_str(&tf("cad.geom.approx", &[("n", F::N(approx))]));
                }
                self.message = msg;
                self.geom.clear();
                self.set_sel(ids.first().cloned());
            }
            Ok(_) => {}
            Err(e) => self.message = e,
        }
    }

    /// `renderGeomBar()` + `addGeometry`: the "Pick lines" bar in the Takeoff panel — what is picked, its total, the
    /// skipped/approximate notes and Add / Clear.
    pub fn geom_bar(&mut self, ui: &mut egui::Ui, t: &Tokens, sheet: &str) {
        use cc_takeoff::cad_ui::GeomTool;
        if self.tool != "cadgeom" {
            return;
        }
        let Some(item) = self.item.as_deref().and_then(|i| self.tk.item(i)).cloned() else { return };
        let name = jv::str(item.get("name")).unwrap_or("").to_string();
        let kind = GeomTool::kind_of(Some(&item));
        ui.separator();
        if self.geom.sel.is_empty() {
            let key = if kind == Some("area") { "cad.geom.hint.area" } else { "cad.geom.hint.linear" };
            ui.label(RichText::new(tf(key, &[("item", F::S(name.clone()))])).small().color(t.text_dim));
        } else if let Some(k) = kind {
            let marks = self.geom.marks(k);
            let n = jv::arr(marks.get("list")).map_or(0, Vec::len) as f64;
            let mut line = String::new();
            if let Some(fpu) = self.ft_per_unit(sheet) {
                let tot = self.geom.totals(k);
                if k == "area" {
                    let area = jv::num(tot.get("area")).unwrap_or(0.0) * fpu * fpu;
                    line =
                        tf("cad.geom.sel.area", &[("n", F::N(n)), ("area", F::S(format!("{} sq ft", cc_takeoff::units::fixed(area, 2))))]);
                } else {
                    let len = jv::num(tot.get("len")).unwrap_or(0.0) * fpu;
                    line = tf("cad.geom.sel.linear", &[("n", F::N(n)), ("len", F::S(cc_takeoff::units::format_ft_in(len, 16.0)))]);
                }
            }
            let skipped = marks.get("skipped");
            let open = jv::num(skipped.and_then(|s| s.get("open"))).unwrap_or(0.0);
            let hatch = jv::num(skipped.and_then(|s| s.get("hatch"))).unwrap_or(0.0);
            let approx = jv::num(marks.get("approx")).unwrap_or(0.0);
            if open > 0.0 {
                line.push(' ');
                line.push_str(&tf("cad.geom.left.open", &[("n", F::N(open))]));
            }
            if hatch > 0.0 {
                line.push(' ');
                line.push_str(&tf("cad.geom.left.hatch", &[("n", F::N(hatch))]));
            }
            if approx > 0.0 {
                line.push(' ');
                line.push_str(&tf("cad.geom.approx", &[("n", F::N(approx))]));
            }
            if !line.is_empty() {
                ui.label(RichText::new(line).small().color(t.text_dim));
            }
        }
        let n_add = kind.map_or(0, |k| jv::arr(self.geom.marks(k).get("list")).map_or(0, Vec::len));
        ui.horizontal(|ui| {
            let label = tf("cad.geom.add", &[("n", F::N(n_add as f64)), ("item", F::S(name.clone()))]);
            if ui.add_enabled(n_add > 0, crate::shell::Btn::new(label)).clicked() {
                self.add_geometry(sheet);
            }
            let can_clear = !self.geom.sel.is_empty();
            if ui.add_enabled(can_clear, crate::shell::Btn::new(cc_takeoff::i18n::t("cad.geom.clear"))).clicked() {
                self.geom.clear();
            }
        });
        if self.geom.truncated {
            ui.label(RichText::new(cc_takeoff::i18n::t("cad.count.truncated")).small().color(t.text_dim));
        }
    }

    /// The kind of thing the tool draws: the current item's type for Draw (linear, area, count), cutout, circle,
    /// cutcircle, a markup tool (note, cloud, highlight), or None (Select).
    pub(crate) fn tool_kind(&self) -> Option<String> {
        match self.tool {
            "draw" => self.item_type(),
            "select" => None,
            t => Some(t.to_string()),
        }
    }

    /// The pick distance in PDF units for `screen` pixels (`px / view.z`).
    pub(crate) fn upx(&self, screen: f64) -> f64 {
        screen * if self.px.is_finite() && self.px > 0.0 { self.px } else { 1.0 }
    }

    /// A click on the sheet at `p` (PDF user space), as takeoffcraft.js `click`: the alignment picks of Compare, a
    /// paste put down, Select picks a mark (Shift adds or takes out), a count mark at once, a note, a cloud's corners,
    /// a circle's centre and edge; otherwise one more point of the run / outline / cut-out (a double-click's second
    /// press, within 3 screen pixels of the last click, adds none; a click by the first corner of an outline closes it;
    /// in arc mode a point on the curve, then the arc's end).
    pub fn click(&mut self, sheet: &str, p: [f64; 2]) {
        self.click_mod(sheet, p, false);
    }

    /// `click` with Shift held (Select: add to or take out of the selection).
    pub fn click_mod(&mut self, sheet: &str, p: [f64; 2], shift: bool) {
        let p = P::new(p[0], p[1]);
        if self.tool == "path" {
            return;
        }
        if self.tool == "cadgeom" {
            if let Some((set, idx)) = self.geom_cad.clone() {
                self.geom.refresh(&set, idx, sheet);
                let tol = self.upx(crate::takeoffedit::HIT);
                self.geom.click(&json!({ "x": p.x, "y": p.y }), tol, shift);
            }
            return;
        }
        if self.cmp.as_ref().is_some_and(|c| c.align.is_some()) {
            self.align_pick(p);
            return;
        }
        if self.paste.is_some() {
            self.place_paste(sheet, p);
            return;
        }
        if self.tool == "select" {
            self.select_at_mod(sheet, [p.x, p.y], shift);
            return;
        }
        let kind = self.tool_kind().unwrap_or_default();
        let item_tool = matches!(self.tool, "draw" | "circle");
        if item_tool && self.item.as_deref().and_then(|i| self.tk.item(i)).is_none() {
            self.set_tool("select");
            self.message = t("tool.err.item");
            return;
        }
        let measures = matches!(kind.as_str(), "linear" | "area" | "cutout" | "circle" | "cutcircle");
        if measures && self.ft_per_unit(sheet).is_none() {
            self.pts.clear();
            self.mid = None;
            self.last_click = None;
            self.message = t("tool.err.noscale.measure");
            return;
        }
        if matches!(kind.as_str(), "cutout" | "cutcircle")
            && self.sel.as_deref().and_then(|m| self.tk.mark(m)).is_none_or(|m| m.get("sheet").and_then(Value::as_str) != Some(sheet))
        {
            self.set_tool("select");
            return;
        }
        let Some(item) = self.item.clone() else { return self.markup_click(sheet, &kind, p) };
        if kind == "count" {
            let mut f = obj(json!({ "item": item, "sheet": sheet, "pts": [{ "x": p.x, "y": p.y }], "kind": "count" }));
            self.in_area(&mut f);
            match self.tk.add_mark(&f) {
                Ok(id) => self.set_sel(id),
                Err(e) => self.message = e,
            }
            return;
        }
        self.markup_click(sheet, &kind, p);
    }

    // ---- arc methods for runs / areas / cut-outs (arc-mode-ui.js over arcmethods.js) ----

    /// `arcPending()`: the chosen method and its inputs while a run, outline or cut-out has a point to start from
    /// (3-Point keeps its own two clicks), else None.
    pub fn arc_pending(&self) -> Option<String> {
        let kind = self.tool_kind().unwrap_or_default();
        if !self.arc || self.arc_method == "3P" || self.pts.is_empty() || !matches!(kind.as_str(), "linear" | "area" | "cutout") {
            return None;
        }
        Some(self.arc_method.clone())
    }

    /// `arcRole()`: the step the arc waits for (`center`, `end`, `angle`, `length`, `direction`, `radius`) or None.
    pub fn arc_role(&self) -> Option<&'static str> {
        let id = self.arc_pending()?;
        crate::markuparc::tkarc::next_role(&id, &self.arc_got)
    }

    /// `arcPrompt()`: the status line's question for the step.
    pub fn arc_prompt(&mut self) {
        if let Some(r) = self.arc_role() {
            self.message = t(&format!("arc.ask.{r}"));
        }
    }

    /// `arcStep(value)`: one input given (a point, or a number from a click or the typing box) — the next prompt, or
    /// the finished arc added to the run (a closing click finishes an area / cut-out).
    pub fn arc_step(&mut self, sheet: &str, value: Value) {
        let Some(id) = self.arc_pending() else { return };
        self.arc_got.push(value);
        if crate::markuparc::tkarc::next_role(&id, &self.arc_got).is_some() {
            self.arc_prompt();
            return;
        }
        let Some(last) = self.pts.last().copied() else { return };
        let r = match crate::markuparc::tkarc::finish(&id, &last, &self.arc_got, self.arc_sign) {
            Ok(r) => r,
            Err(e) => {
                self.arc_got.pop();
                self.message = t(&format!("arc.err.{e}"));
                return;
            }
        };
        self.arc_got.clear();
        let kind = self.tool_kind().unwrap_or_default();
        let mut end = r.end;
        let mut b = r.b;
        let mut closing = false;
        if matches!(kind.as_str(), "area" | "cutout")
            && self.pts.len() >= 2
            && let Some(f0) = self.pts.first().copied()
            && (f0.x - end.x).hypot(f0.y - end.y) <= self.upx(9.0)
        {
            closing = true;
            end = f0;
            let b2 = cc_takeoff::geom::bulge_through(&last, &r.mid, &end);
            if b2 != 0.0 && b2.is_finite() {
                b = b2;
            }
        }
        if let Some(l) = self.pts.last_mut() {
            *l = P::arc(last.x, last.y, if b != 0.0 && b.is_finite() { b } else { 0.0 });
        }
        if closing {
            self.finish(sheet);
            return;
        }
        if self.pts.len() < MAX_PTS {
            self.pts.push(P::new(end.x, end.y));
            self.note_deduct(&kind);
        }
        self.message.clear();
    }

    /// The rest of `click`: markups, then the draft's points.
    fn markup_click(&mut self, sheet: &str, kind: &str, p: P) {
        match kind {
            "note" => {
                self.note_at(sheet, p);
                return;
            }
            "cloud" | "highlight" => {
                match self.note_start.take() {
                    None => {
                        self.note_start = Some(p);
                        self.message = t(&format!("help.{kind}.2"));
                    }
                    Some(a) => self.box_note(sheet, kind, a, p),
                }
                return;
            }
            "linear" | "area" | "cutout" | "circle" | "cutcircle" => {}
            _ => return,
        }
        let run = matches!(kind, "linear" | "area" | "cutout");
        if run
            && let Some(l) = self.last_click
            && (l.x - p.x).hypot(l.y - p.y) <= self.upx(3.0)
        {
            return;
        }
        self.last_click = Some(p);
        if matches!(kind, "circle" | "cutcircle") {
            match self.pts.first().copied() {
                None => self.pts.push(p),
                Some(c) => self.finish_circle(sheet, c, p),
            }
            return;
        }
        let outline = matches!(kind, "area" | "cutout");
        let near_first = |me: &Self| me.pts.first().is_some_and(|f0| (f0.x - p.x).hypot(f0.y - p.y) <= me.upx(9.0));
        if self.arc && !self.pts.is_empty() {
            // arc mode: 3-Point takes a point on the curve then the end; the other methods ask their own steps
            if self.arc_method != "3P" {
                let Some(last) = self.pts.last().copied() else { return };
                let got = self.arc_got.clone();
                let v = crate::markuparc::tkarc::click_value(&self.arc_method, &last, &got, &p, self.arc_sign);
                self.arc_step(sheet, v);
                return;
            }
            let Some(mid) = self.mid.take() else {
                self.mid = Some(p);
                return;
            };
            let Some(last) = self.pts.last().copied() else { return };
            let closing = outline && self.pts.len() >= 2 && near_first(self);
            let end = if closing { self.pts.first().copied().unwrap_or(p) } else { p };
            let b = cc_takeoff::geom::bulge_through(&last, &mid, &end);
            if let Some(l) = self.pts.last_mut() {
                *l = P::arc(last.x, last.y, if b != 0.0 && !b.is_nan() { b } else { 0.0 });
            }
            if closing {
                self.finish(sheet);
                return;
            }
            self.pts.push(P::new(end.x, end.y));
            self.note_deduct(kind);
            return;
        }
        if outline && self.pts.len() >= 3 && near_first(self) {
            self.finish(sheet);
            return;
        }
        if self.pts.len() < MAX_PTS {
            self.pts.push(p);
            self.note_deduct(kind);
        }
    }

    /// noteDeduct: in deduct mode the segment a run just gained is a deduct.
    fn note_deduct(&mut self, kind: &str) {
        if kind != "linear" || self.pts.len() < 2 {
            return;
        }
        let i = self.pts.len() - 2;
        if self.deduct {
            self.ded.insert(i);
        } else {
            self.ded.remove(&i);
        }
    }

    /// The draft is dropped (Esc, another tool).
    pub fn cancel_draft(&mut self) {
        self.pts.clear();
        self.ded.clear();
        self.mid = None;
        self.arc_got.clear();
        self.last_click = None;
        self.drag = None;
        self.note_start = None;
    }

    /// Finish the run / outline / cut-out being clicked (double-click or Enter), as `finishDraft`: points on the one
    /// before (2 screen px) are dropped, the run keeps its deducts on the right segments (its last point starts no arc),
    /// and the checks of 0.5 apply.
    pub fn finish(&mut self, sheet: &str) {
        let raw = std::mem::take(&mut self.pts);
        let ded0 = std::mem::take(&mut self.ded);
        self.mid = None;
        self.arc_got.clear();
        self.last_click = None;
        let Some(ty) = self.tool_kind().filter(|k| matches!(k.as_str(), "linear" | "area" | "cutout")) else { return };
        let Some(item) = self.item.clone().or_else(|| (ty == "cutout").then(String::new)) else { return };
        let tol = self.upx(2.0);
        let near = |a: &P, b: &P| (a.x - b.x).hypot(a.y - b.y) <= tol;
        let mut kept: Vec<P> = Vec::new();
        let mut ded: Vec<usize> = Vec::new();
        for (j, p) in raw.iter().enumerate() {
            if kept.last().is_some_and(|l| near(l, p)) {
                continue;
            }
            kept.push(*p);
            if ty == "linear" && j > 0 && kept.len() > 1 && ded0.contains(&(j - 1)) {
                let k = kept.len() - 2;
                if !ded.contains(&k) {
                    ded.push(k);
                }
            }
        }
        if ty != "linear" {
            while kept.len() > 3
                && kept.get(kept.len() - 2).is_some_and(|q| !q.has_b())
                && kept.first().zip(kept.last()).is_some_and(|(a, b)| near(a, b))
            {
                kept.pop();
            }
        } else if let Some(l) = kept.last_mut() {
            l.b = 0.0;
        }
        let pts: Vec<Value> = kept.iter().map(pt_json).collect();
        match ty.as_str() {
            "linear" => {
                if kept.len() < 2 {
                    self.message = t("run.err.points");
                    return;
                }
                if !ded.is_empty() && ded.len() >= kept.len() - 1 {
                    self.message = t("deduct.all");
                    return;
                }
                let mut f = obj(json!({ "item": item, "sheet": sheet, "pts": pts, "kind": "linear" }));
                if !ded.is_empty() {
                    f.insert("deducts".into(), json!(ded));
                }
                self.in_area(&mut f);
                match self.tk.add_mark(&f) {
                    Ok(id) => self.set_sel(id),
                    Err(e) => self.message = e,
                }
            }
            "area" => {
                if let Some(why) = cc_takeoff::geom::outline_problem(&kept, "area") {
                    self.message = why;
                    return;
                }
                let backout = self.tk.item(&item).is_some_and(|it| it.get("backout") == Some(&Value::Bool(true)));
                if backout && !cc_takeoff::geom::is_convex(&kept) {
                    self.message = t("backout.convex");
                    return;
                }
                let mut f = obj(json!({ "item": item, "sheet": sheet, "pts": pts, "kind": "area" }));
                self.in_area(&mut f);
                match self.tk.add_mark(&f) {
                    Ok(id) => self.set_sel(id),
                    Err(e) => self.message = e,
                }
            }
            _ => self.add_hole(&kept, pts, "Cut-out", "cutout.added"),
        }
    }

    /// A hole in the selected area (a cut-out or a round one), checked as holes.js does.
    fn add_hole(&mut self, ring: &[P], pts: Vec<Value>, label: &str, done: &str) {
        let Some(m) = self.sel.as_deref().and_then(|i| self.tk.mark(i)).cloned() else { return };
        let outer = cc_takeoff::model::pts_of(m.get("pts"));
        let holes = cc_takeoff::model::holes_of(m.get("holes"));
        if let Some(why) = cc_takeoff::geom::hole_problem(&outer, &holes, ring) {
            self.message = why;
            return;
        }
        let mut hl = m.get("holes").and_then(Value::as_array).cloned().unwrap_or_default();
        hl.push(Value::Array(pts));
        let id = m.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        match self.tk.update_mark(&id, &obj(json!({ "holes": hl })), Some(label)) {
            Ok(_) => self.message = t(done),
            Err(e) => self.message = e,
        }
    }

    /// finishCircle: a circle as two half-circle arcs (exact area and perimeter), a new area or a round cut-out.
    fn finish_circle(&mut self, sheet: &str, c: P, edge: P) {
        self.pts.clear();
        self.last_click = None;
        let r = cc_takeoff::geom::dist(&c, &edge);
        if r < self.upx(3.0) {
            self.message = t("circle.err.small");
            return;
        }
        let ring = [P::arc(c.x + r, c.y, 1.0), P::arc(c.x - r, c.y, 1.0)];
        let pts: Vec<Value> = ring.iter().map(pt_json).collect();
        if self.tool == "cutcircle" {
            self.add_hole(&ring, pts, &t("undo.cutout.round"), "cutout.round.added");
            return;
        }
        let Some(item) = self.item.clone() else { return };
        let mut f = obj(json!({ "item": item, "sheet": sheet, "pts": pts, "kind": "area" }));
        self.in_area(&mut f);
        match self.tk.add_mark(&f) {
            Ok(id) => self.set_sel(id),
            Err(e) => self.message = e,
        }
    }

    /// The right-hand panel: the sheet's scale, the items with their quantities, the estimate's totals.
    /// TakeoffCraft's tools as 0.7's toolbar (ui.inc's Takeoff group): Select, the item's measure, Circle, Arc and
    /// Deduct (on / off), the Notes menu, 3D. Each button's id is what [`Self::toolbar_click`] takes.
    pub fn toolbar_groups(&self) -> Vec<crate::shell::ToolGroup> {
        use crate::shell::{Tool, ToolGroup};
        let tr = cc_takeoff::i18n::t;
        let ty = self.item_type();
        let draw = ty.as_deref().map_or_else(|| tr("tool.linear"), |t| tr(&format!("tool.{t}")));
        let draw_icon = match ty.as_deref() {
            Some("area") => "pentagon",
            Some("count") => "grid-dots",
            _ => "arrow-90deg-up",
        };
        let export = [
            ("xlsx", "tool.export-xlsx", "file-earmark-arrow-down"),
            ("csv", "tool.export-csv", "card-text"),
            ("pdf", "tool.export-pdf", "printer"),
            ("project", "tool.save-project", "download"),
        ]
        .iter()
        .map(|(k, key, icon)| Tool::new(format!("export:{k}"), icon, tr(key)).tip(tr(&format!("{key}.title"))))
        .collect();
        let edit = vec![
            Tool::new("undo", "arrow-counterclockwise", tr("tool.undo")).enabled(if self.live_on {
                self.live_can.0
            } else {
                self.tk.can_undo()
            }),
            Tool::new("redo", "arrow-clockwise", tr("tool.redo")).enabled(if self.live_on { self.live_can.1 } else { self.tk.can_redo() }),
            Tool::new("edit:copy", "copy", tr("edit.copy")),
            Tool::new("edit:paste", "clipboard-plus", tr("edit.paste")),
            Tool::new("menu:edit", "three-dots", tr("edit.more")),
        ];
        vec![
            ToolGroup { label: tr("group.export"), tools: export },
            ToolGroup {
                label: tr("group.takeoff"),
                tools: vec![
                    Tool::new("tool:select", "cursor", tr("tool.select")).on(self.tool == "select"),
                    Tool::new("tool:draw", draw_icon, draw).on(self.tool == "draw"),
                    Tool::new("tool:circle", "circle", tr("tool.circle")).on(self.tool == "circle"),
                    Tool::new("arc", "bezier2", tr("tool.arc")).tip(tr("tool.arc.title")).on(self.arc),
                    Tool::new("deduct", "dash-lg", tr("toolbar.deduct")).tip(tr("toolbar.deduct.title")).on(self.deduct),
                    Tool::new("menu:notes", "sticky", tr("note.menu"))
                        .tip(tr("note.menu.title"))
                        .on(matches!(self.tool, "note" | "cloud" | "highlight")),
                    Tool::new("3d", "box", tr("d3.button")).tip(tr("d3.button.title")),
                    Tool::new("tagqty", "tag", tr("eg915.tool")).tip(tr("eg915.tool.title")),
                    Tool::new("cadcount", "collection", tr("input.lbl.ribbon.cadcount")).tip(tr("cad.count.needs")),
                    Tool::new("cadgeom", "bounding-box", tr("input.lbl.ribbon.cadgeom")).tip(tr("help.cadgeom")).on(self.tool == "cadgeom"),
                    Tool::new("learned", "lightbulb", tr("sx.su811.tool")).tip(self.learn_tool_tip()),
                    Tool::new("prices", "currency-dollar", tr("eg68.tool")).tip(self.prices_tool_tip()),
                ],
            },
            ToolGroup { label: tr("group.edit"), tools: edit },
        ]
    }

    /// The Edit group's More menu: cut, paste in place, duplicate, select all / none.
    pub fn edit_menu(&mut self, ui: &mut egui::Ui, sheet: &str) {
        for (a, k) in [
            ("cut", "edit.cut"),
            ("paste-in-place", "edit.paste_in_place"),
            ("duplicate", "edit.duplicate"),
            ("select-all", "edit.select_all"),
            ("select-none", "edit.select_none"),
        ] {
            if ui.add(crate::shell::Btn::new(cc_takeoff::i18n::t(k))).clicked() {
                let _ = self.edit(sheet, a);
                ui.close();
            }
        }
    }

    /// A toolbar button pressed (see [`Self::toolbar_groups`]).
    pub fn toolbar_click(&mut self, id: &str, sheet: &str) {
        match id {
            "undo" => self.history(false),
            "redo" => self.history(true),
            "export:xlsx" => self.export = Some("xlsx"),
            "export:csv" => self.export = Some("csv"),
            "export:pdf" => self.export = Some("pdf"),
            "export:project" => self.export = Some("project"),
            x if x.starts_with("edit:") => {
                let _ = self.edit(sheet, x.trim_start_matches("edit:"));
            }
            "tool:select" => {
                self.set_tool("select");
            }
            "tool:draw" => {
                self.set_tool("draw");
            }
            "tool:circle" => {
                self.set_tool("circle");
            }
            "arc" => {
                self.toggle_arc(!self.arc);
            }
            "deduct" => {
                self.toggle_deduct(!self.deduct);
            }
            "3d" => self.want_3d = true,
            "tagqty" => self.tagqty.open = true,
            "cadcount" => self.cad.open = true,
            "cadgeom" => {
                self.set_tool("cadgeom");
            }
            "learned" => self.learn.open = true,
            "prices" => self.prices_open(),
            "live" => self.want_live = true,
            _ => {}
        }
    }

    /// The Notes menu's items (note, cloud, highlight).
    pub fn notes_menu(&mut self, ui: &mut egui::Ui) {
        for k in ["note", "cloud", "highlight"] {
            if ui.selectable_label(self.tool == k, cc_takeoff::i18n::t(&format!("tool.{k}"))).clicked() {
                self.set_tool(match k {
                    "note" => "note",
                    "cloud" => "cloud",
                    _ => "highlight",
                });
                ui.close();
            }
        }
    }

    pub fn panel(&mut self, ui: &mut egui::Ui, t: &Tokens, sheet: &str, user_unit: f64, size: Option<&cc_takeoff::pagesize::PageSize>) {
        crate::shell::h(ui, t, &cc_takeoff::i18n::t("group.takeoff"));
        // the sheet bar's size label (sheet-list-ui.js showSheet): "A4, portrait · 210 × 297 mm"
        if let Some(z) = size {
            let custom = cc_takeoff::i18n::t("psize.custom");
            let orient = cc_takeoff::i18n::t(&format!("psize.orient.{}", z.orient));
            let mut label = ui.label(RichText::new(cc_takeoff::pagesize::size_label(z, &custom, &orient)).small().color(t.text_dim));
            if z.custom
                && let Some(near) = z.near_name
            {
                label =
                    label.on_hover_text(tf("psize.near", &[("name", F::S(near.to_string())), ("mm", F::N(z.near_delta.unwrap_or(0.0)))]));
            }
        }
        // scale
        let cur = self
            .tk
            .scale_of(sheet)
            .and_then(|s| s.get("label"))
            .and_then(Value::as_str)
            .map_or_else(|| cc_takeoff::i18n::t("sheetbar.noscale"), str::to_string);
        let mut pick: Option<&'static str> = None;
        let l = ui.label(RichText::new(cc_takeoff::i18n::t("scale.preset.aria")).small());
        let _ = egui::ComboBox::from_id_salt("tk_scale")
            .selected_text(cur)
            .width(ui.available_width().clamp(80.0, 220.0))
            .show_ui(ui, |ui| {
                for p in &cc_takeoff::units::PRESETS {
                    if ui.selectable_label(false, format!("{}  ({})", p.label, p.group)).clicked() {
                        pick = Some(p.key);
                    }
                }
            })
            .response
            .labelled_by(l.id);
        if let Some(k) = pick {
            self.set_preset(sheet, k, user_unit);
        }
        // the tools are in the toolbar over the sheet (0.7's Takeoff group: `toolbar_groups`)
        self.areas_row(ui);
        ui.separator();
        // items
        let q = quantities(&self.tk.state, &QOpts::default());
        let mut select: Option<String> = None;
        let mut remove: Option<String> = None;
        for it in self.tk.items() {
            let id = it.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            let name = it.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            let ty = it.get("type").and_then(Value::as_str).unwrap_or("");
            let color = it.get("color").and_then(Value::as_str).and_then(|c| crate::pdfview::hex_color(c, 1.0)).unwrap_or(Color32::GRAY);
            let tot = q.get(&id).map(|x| &x.tot);
            let amount = match (ty, tot) {
                ("count", Some(t)) => format!("{} ea", qty(t.count)),
                ("linear", Some(t)) => format!("{} ft", qty(t.length_ft)),
                ("area", Some(t)) => format!("{} sf", qty(t.area_sqft)),
                _ => String::new(),
            };
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 2.0, color);
                let on = self.item.as_deref() == Some(id.as_str());
                if ui.selectable_label(on, format!("{name}  ·  {amount}")).clicked() {
                    select = Some(id.clone());
                }
                if ui.small_button(cc_takeoff::i18n::t("packs.remove")).clicked() {
                    remove = Some(id.clone());
                }
            });
        }
        if let Some(id) = select {
            self.item = Some(id);
            self.pts.clear();
            self.ded.clear();
            if self.tool == "select" {
                self.tool = "draw";
            }
        }
        if let Some(id) = remove {
            let _ = self.tk.remove_item(&id);
            if self.item.as_deref() == Some(id.as_str()) {
                self.item = None;
            }
        }
        // add an item
        ui.add_space(4.0);
        ui.add(
            crate::shell::field(&mut self.new_name)
                .hint_text(cc_takeoff::i18n::t("items.new.placeholder"))
                .desired_width(ui.available_width()),
        );
        ui.horizontal(|ui| {
            for (ty, label) in [
                ("count", cc_takeoff::i18n::t("type.count")),
                ("linear", cc_takeoff::i18n::t("type.linear")),
                ("area", cc_takeoff::i18n::t("type.area")),
                ("fixed", cc_takeoff::i18n::t("type.fixed")),
            ] {
                ui.radio_value(&mut self.new_type, ty.to_string(), label);
            }
        });
        if ui.add(crate::shell::Btn::new(cc_takeoff::i18n::t("items.new"))).clicked() {
            let name = if self.new_name.trim().is_empty() {
                format!("Item {}", self.tk.items().len() + 1)
            } else {
                self.new_name.trim().to_string()
            };
            let ty = self.new_type.clone();
            self.add_item(&name, &ty);
            self.new_name.clear();
        }
        if self.item.is_some() {
            ui.separator();
            egui::CollapsingHeader::new(RichText::new(cc_takeoff::i18n::t("item.h")).strong().family(crate::theme::bold_family()))
                .id_salt("tk_item_props")
                .default_open(true)
                .show(ui, |ui| {
                    self.item_props(ui, t);
                });
        }
        if self.sel.is_some() {
            ui.separator();
            self.mark_props(ui, t);
        }
        if self.sel_note.is_some() {
            ui.separator();
            self.note_props(ui, t);
        }
        if self.tk.state.get("groups").and_then(Value::as_array).is_some_and(|g| !g.is_empty()) {
            ui.separator();
            self.groups_list(ui, t);
        }
        if self.tk.state.get("notes").and_then(Value::as_array).is_some_and(|g| !g.is_empty()) {
            ui.separator();
            self.notes_list(ui, t);
        }
        self.note_window(ui.ctx());
        self.group_window(ui.ctx());
        ui.separator();
        let e = cc_takeoff::model::base_estimate(&self.tk.state);
        ui.label(format!(
            "{} · {} ${:.2}",
            cc_takeoff::i18n::tn("n.marks", self.tk.marks().len() as f64),
            cc_takeoff::i18n::t("x.sheet.estimate"),
            e.total / 100.0
        ));
        if e.unscaled > 0.0 {
            ui.label(RichText::new(cc_takeoff::i18n::tn("qty.warn.unscaled", e.unscaled)).color(t.text_dim));
        }
        ui.separator();
        egui::CollapsingHeader::new(RichText::new(cc_takeoff::i18n::t("qty.h")).strong().family(crate::theme::bold_family()))
            .id_salt("tk_qty")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (m, label) in [("item", "By item"), ("sheet", "By sheet"), ("area", "By area")] {
                        ui.selectable_value(&mut self.qty_mode, m.to_string(), label);
                    }
                });
                if self.qty_mode == "area" {
                    self.by_area(ui, t);
                } else {
                    self.qty_table(ui, t, &q, "panel");
                }
            });
        self.autocount_panel(ui, t);
        self.countall_panel(ui, t);
        self.learn_offer_bar(ui, t, sheet);
        self.area_windows(ui.ctx());
        // Export and Edit are in the toolbar over the sheet (0.7's groups: `toolbar_groups`)
        if !self.message.is_empty() {
            ui.label(RichText::new(&self.message).color(t.text_dim));
        }
    }

    /// The current item's count marks on `sheet` (Auto count marks matches over them as already counted).
    pub fn own_counts(&self, sheet: &str) -> Vec<[f64; 2]> {
        let Some(item) = self.item.as_deref() else { return Vec::new() };
        self.tk
            .marks()
            .iter()
            .filter(|m| m.get("item").and_then(Value::as_str) == Some(item) && m.get("sheet").and_then(Value::as_str) == Some(sheet))
            .filter_map(|m| cc_takeoff::model::pts_of(m.get("pts")).first().map(|p| [p.x, p.y]))
            .collect()
    }

    /// Whether the current item takes count marks (Auto count needs one).
    pub fn counts(&self) -> bool {
        self.item
            .as_deref()
            .and_then(|i| self.tk.item(i))
            .is_some_and(|it| cc_takeoff::model::kinds_of(Some(it)).iter().any(|k| k == "count"))
    }

    /// `ensureItem('count')`: the current item if it takes counts, else the last count item, else ask for one.
    pub fn ensure_count(&mut self) -> bool {
        if self.counts() {
            return true;
        }
        let last = self.tk.items().iter().rev().find(|i| i.get("type").and_then(Value::as_str) == Some("count")).cloned();
        match last {
            Some(it) => {
                self.item = it.get("id").and_then(Value::as_str).map(str::to_string);
                let name = it.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                self.message = tf("tool.taking", &[("item", F::S(name))]);
                true
            }
            None => {
                self.message = t("tool.make.count");
                false
            }
        }
    }

    /// Auto count's part of the panel: the tool, any angle, then the review (summary, match slider, add / discard).
    fn autocount_panel(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        use cc_takeoff::i18n::{t as tr, tn};
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let b = ui.selectable_label(self.ac_tool, tr("tool.autocount")).on_hover_text(tr("tool.autocount.title"));
            if b.clicked() {
                self.ac_tool = !self.ac_tool;
                self.ac_box = None;
                if self.ac_tool {
                    self.ensure_count();
                }
            }
            ui.checkbox(&mut self.ac_any, tr("ac.angle"));
        });
        let mut accept = false;
        let mut discard = false;
        if let Some(ac) = self.ac.as_mut() {
            ui.label(RichText::new(ac.summary()).color(t.text));
            ui.horizontal(|ui| {
                let l = ui.label(tr("ac.match"));
                ui.add(
                    egui::Slider::new(&mut ac.threshold, crate::autocount::FLOOR..=1.0)
                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                )
                .labelled_by(l.id);
            });
            let n = ac.adding().len();
            ui.horizontal(|ui| {
                if ui.add_enabled(n > 0, crate::shell::Btn::new(tn("ac.accept", n as f64))).clicked() {
                    accept = true;
                }
                if ui.add(crate::shell::Btn::new(tr("ac.discard"))).clicked() {
                    discard = true;
                }
            });
        }
        if accept {
            self.accept_autocount();
        }
        if discard {
            self.ac = None;
            self.message = tr("ac.discarded");
        }
    }

    /// Add the kept matches (one undo step) and end the review.
    pub fn accept_autocount(&mut self) {
        let Some(ac) = self.ac.take() else { return };
        // 0.8 SU.811: a learned symbol's search adds its marks (and its item) through `acceptLearned`
        if ac.learned.is_some() {
            self.learn_accept_learned(&ac);
            return;
        }
        let name = self.tk.item(&ac.item).and_then(|it| it.get("name")).and_then(Value::as_str).unwrap_or("").to_string();
        match ac.accept(&mut self.tk) {
            Ok(0) => {}
            Ok(n) => {
                let fills = [("n", F::N(n as f64)), ("item", F::S(name)), ("mod", F::S("Ctrl".into()))];
                self.message = tf("ac.added", &fills);
                // 0.8 SU.811: remember the symbol the person just confirmed
                self.learn_confirmed(&ac, n);
            }
            Err(e) => self.message = e,
        }
    }

    /// Whether an Auto count search is running on its own thread (desktop).
    pub fn autocount_running(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.ac_job.is_some();
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// Whether a Count everything search is running on its own thread (desktop).
    pub fn ca_job_active(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.ca_job.is_some();
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// Drop the running Count everything search's messages (the thread finishes on its own; its result is ignored).
    pub fn ca_stop(&mut self) {
        self.ca = None;
        self.ca_box = None;
        self.ca_start = false;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.ca_job = None;
        }
    }

    /// `app.sheets()`' keys in the order opened (each file's pages): the sheet order Count everything counts in.
    pub fn sheet_order(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(files) = self.tk.state.get("files").and_then(Value::as_array) {
            for f in files {
                let hash = f.get("hash").and_then(Value::as_str).unwrap_or("");
                let pages = f.get("pages").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as usize;
                for i in 0..pages {
                    out.push(format!("{hash}:{i}"));
                }
            }
        }
        out
    }

    /// `accept(label)`: the counted symbols become count marks in ONE undo step (`addCountedMany`), the session
    /// closes; → `{n, items}` or `None` when nothing was added (the JS `accept`).
    pub fn accept_countall(&mut self) -> Option<Value> {
        self.accept_countall_label(None)
    }

    /// The same Add with an undo label (the assistant's `legend_count_add` says "Assistant: count everything (legend)").
    pub fn accept_countall_label(&mut self, label: Option<&str>) -> Option<Value> {
        let mut ca = self.ca.take()?;
        let area = self.cur_area.clone();
        // learn-ui.js `ctx.learn(...)`: the accepted legend symbols teach Auto count's local memory
        let ft = self.ft_per_unit(&ca.legend_sheet);
        match ca.accept(&mut self.tk, label, area.as_deref()) {
            Ok(Some(r)) => {
                let n = r.get("n").and_then(Value::as_u64).unwrap_or(0);
                let items = r.get("items").and_then(Value::as_u64).unwrap_or(0);
                if let Some(runs) = r.get("runs") {
                    self.learn_from_countall(runs, ft);
                }
                if let Some(id) =
                    r.get("out").and_then(Value::as_array).and_then(|a| a.first()).and_then(|x| x.get("item")).and_then(Value::as_str)
                {
                    self.item = Some(id.to_string());
                }
                self.message = tf("eg67.added", &[("n", F::N(n as f64)), ("items", F::N(items as f64)), ("mod", F::S("Ctrl".into()))]);
                self.ca_stop();
                Some(json!({"n": n, "items": items}))
            }
            Ok(None) => {
                self.ca_stop();
                None
            }
            Err(e) => {
                self.message = e;
                self.ca = Some(ca);
                None
            }
        }
    }

    /// Count everything's part of the panel (countall-ui.js `render`): the tool, the legend read (symbols with their
    /// names and problems, any angle, Start / Cancel), then the finds (summary, match level, look-alikes, counts per
    /// symbol with links to their sheets, Add / Discard).
    fn countall_panel(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        use cc_takeoff::i18n::{t as tr, tf as trf, tn as trn};
        ui.separator();
        let b = ui.selectable_label(self.ca_tool, tr("eg67.tool")).on_hover_text(tr("eg67.tool.title"));
        if b.clicked() {
            self.ca_tool = !self.ca_tool;
            self.ca_box = None;
        }
        let Some(mut ca) = self.ca.take() else { return };
        let order = self.sheet_order();
        let n_sheets = order.len();
        let phase = ca.phase;
        let running = phase == crate::countall_ui::Phase::Run || self.ca_job_active();
        let (mut start, mut close, mut accept, mut discard) = (false, false, false, false);
        let mut goto: Option<String> = None;
        ui.label(RichText::new(tr("eg67.h")).strong().family(crate::theme::bold_family()));
        if phase == crate::countall_ui::Phase::Review || phase == crate::countall_ui::Phase::Run {
            let sheets_word = trn("ac.sheets", n_sheets as f64);
            ui.label(RichText::new(trf("eg67.lead", &[("sheets", F::S(sheets_word))])).small().color(t.text_dim));
            for e in ca.entries.iter_mut() {
                let problem = e.get("problem").cloned().unwrap_or(Value::Null);
                let bad = !(problem.is_null() || problem == Value::Bool(false));
                ui.horizontal(|ui| {
                    let mut on = e.get("on").and_then(Value::as_bool).unwrap_or(true);
                    if ui.add_enabled(!bad && !running, egui::Checkbox::new(&mut on, "")).changed() {
                        e["on"] = Value::Bool(on);
                    }
                    if let Some(tpl) = e.get("tpl") {
                        ca_thumb(ui, t, tpl);
                    }
                    ui.vertical(|ui| {
                        let mut name = e.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                        let edit = egui::TextEdit::singleline(&mut name).desired_width(140.0).char_limit(80);
                        if ui.add_enabled(!bad && !running, edit).changed() {
                            e["name"] = Value::String(cc_m3d::js::trim(&name).to_string());
                        }
                        if bad {
                            let why = trf("eg67.problem", &[("why", F::S(jv::to_string(Some(&problem))))]);
                            ui.label(RichText::new(why).small().color(t.text_dim));
                        }
                    });
                });
            }
            let mut any = ca.any_angle;
            if ui.add_enabled(!running, egui::Checkbox::new(&mut any, tr("eg67.any"))).changed() {
                ca.any_angle = any;
            }
            if ca.any_angle {
                ui.label(RichText::new(tr("eg67.any.hint")).small().color(t.text_dim));
            }
            if running {
                let i = ((ca.progress * n_sheets as f64).round() + 1.0).min(n_sheets as f64);
                ui.add(egui::ProgressBar::new(ca.progress.clamp(0.0, 1.0) as f32).show_percentage());
                let where_ = trf("eg67.running", &[("i", F::N(i)), ("n", F::N(n_sheets as f64))]);
                ui.label(RichText::new(where_).small().color(t.text_dim));
                if ui.add(crate::shell::Btn::new(tr("btn.cancel"))).clicked() {
                    close = true;
                }
            } else {
                let n_on = ca
                    .entries
                    .iter()
                    .filter(|e| {
                        e.get("on").and_then(Value::as_bool) == Some(true)
                            && e.get("problem").is_none_or(|p| p.is_null() || p == &Value::Bool(false))
                    })
                    .count();
                let label = trf("eg67.start", &[("n", F::S(trn("ac.sheets", n_sheets as f64)))]);
                ui.horizontal(|ui| {
                    if ui.add_enabled(n_on > 0 && n_sheets > 0, crate::shell::Btn::new(label)).clicked() {
                        start = true;
                    }
                    if ui.add(crate::shell::Btn::new(tr("btn.cancel"))).clicked() {
                        close = true;
                    }
                });
            }
        } else {
            let n_live = ca.tal.get("all").and_then(Value::as_u64).unwrap_or(0);
            let sheets_with = ca.tal.get("sheets").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
            let seconds = ((ca.ms / 100.0).round() / 10.0).max(0.1);
            let mut summary = trf(
                "eg67.found",
                &[("n", F::N(n_live as f64)), ("sheets", F::S(trn("ac.sheets", sheets_with as f64))), ("s", F::N(seconds))],
            );
            if ca.skipped > 0 {
                summary = format!("{summary} {}", trn("eg67.skipped", ca.skipped as f64));
            }
            ui.label(RichText::new(summary).small().color(t.text_dim));
            let mut th = ca.th;
            let l = ui.label(trf("eg67.level", &[("pct", F::N((ca.th * 100.0).round()))]));
            let slider = egui::Slider::new(&mut th, crate::countall_ui::FLOOR..=1.0)
                .step_by(0.01)
                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0));
            if ui.add(slider).labelled_by(l.id).changed() {
                ca.set_level(th);
            }
            let mixed: Vec<String> = ca
                .mixed
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .map(|m| {
                    let key = m.get(0).and_then(Value::as_str).unwrap_or("");
                    let mut parts = key.split('|');
                    let a = parts.next().unwrap_or("");
                    let b = parts.next().unwrap_or("");
                    let n = m.get(1).and_then(Value::as_u64).unwrap_or(0);
                    trf("eg67.mixed", &[("a", F::S(ca.name_of(a))), ("b", F::S(ca.name_of(b))), ("n", F::N(n as f64))])
                })
                .collect();
            if !mixed.is_empty() {
                ui.label(RichText::new(mixed.join(" ")).small().color(t.text_dim));
            }
            let title_of = |k: &str| self.sheet_label(k);
            let total = ca.tal.get("total").cloned().unwrap_or_else(|| json!({}));
            for e in ca.entries.iter() {
                let problem = e.get("problem").cloned().unwrap_or(Value::Null);
                let bad = !(problem.is_null() || problem == Value::Bool(false));
                if e.get("on").and_then(Value::as_bool) != Some(true) || bad {
                    continue;
                }
                let id = e.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                let name = e.get("name").and_then(Value::as_str).unwrap_or(&id).to_string();
                let tot = total.get(&id).and_then(Value::as_u64).unwrap_or(0);
                ui.horizontal(|ui| {
                    if let Some(tpl) = e.get("tpl") {
                        ca_thumb(ui, t, tpl);
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(name).strong());
                            ui.label(RichText::new(tot.to_string()).strong());
                        });
                        ui.horizontal_wrapped(|ui| {
                            for l in crate::countall_ui::links_for(&id, &ca.tal, &order, &title_of) {
                                let title = l.get("title").and_then(Value::as_str).unwrap_or("").to_string();
                                let n = l.get("n").and_then(Value::as_u64).unwrap_or(0);
                                let text = trf("eg67.sheetn", &[("title", F::S(title.clone())), ("n", F::N(n as f64))]);
                                if ui.link(text).on_hover_text(trf("eg67.go", &[("sheet", F::S(title))])).clicked() {
                                    goto = l.get("sheet").and_then(Value::as_str).map(str::to_string);
                                }
                            }
                        });
                    });
                });
            }
            ui.horizontal(|ui| {
                let label = trf("eg67.add", &[("n", F::N(n_live as f64))]);
                if ui.add_enabled(n_live > 0, crate::shell::Btn::new(label)).clicked() {
                    accept = true;
                }
                if ui.add(crate::shell::Btn::new(tr("ac.discard"))).clicked() {
                    discard = true;
                }
            });
        }
        self.ca = Some(ca);
        if let Some(g) = goto {
            self.goto = Some(g);
        }
        if start {
            self.ca_start = true;
        }
        if accept {
            self.accept_countall();
        }
        if discard {
            self.ca_stop();
            self.message = tr("ac.discarded");
        }
        if close {
            self.ca_stop();
        }
    }

    /// The marks of `sheet` and everything over them (drawOverlay): flags, the marks (a dragged one where it is being
    /// dragged), markups, typical group boxes, the selection's corners and arc handles with the selected mark's
    /// measurements, the draft with its rubber band, Auto count, the paste on the pointer. `at`: PDF user space → screen.
    pub fn draw(&self, painter: &egui::Painter, sheet: &str, at: &dyn Fn(f64, f64) -> Pos2) {
        let color_of = |item: &str| {
            self.tk
                .item(item)
                .and_then(|it| it.get("color"))
                .and_then(Value::as_str)
                .and_then(|c| crate::pdfview::hex_color(c, 1.0))
                .unwrap_or(Color32::from_rgb(0x2f, 0x6f, 0xde))
        };
        let path = |pts: &[P], closed: bool| -> Vec<Pos2> {
            let mut r: Vec<Pos2> = cc_takeoff::geom::flatten(pts, closed).iter().map(|p| at(p.x, p.y)).collect();
            if closed && let Some(f) = r.first().copied() {
                r.push(f);
            }
            r
        };
        let action = Color32::from_rgb(0x1e, 0x48, 0xc8);
        let ink = Color32::from_rgb(0x17, 0x20, 0x2b);
        self.draw_compare(painter, sheet, at);
        // "Pick lines" (cad-geom-ui.js drawCadGeom): the object under the pointer (2 px, dim) and the picked ones
        // (3 px, with a light fill on a closed convex outline, 18 %) in the active item's colour
        if self.tool == "cadgeom" && !self.geom.items.is_empty() {
            let color = self
                .item
                .as_deref()
                .and_then(|i| self.tk.item(i))
                .and_then(|it| it.get("color"))
                .and_then(Value::as_str)
                .and_then(|c| crate::pdfview::hex_color(c, 1.0))
                .unwrap_or(action);
            let hit_id = if self.geom_box.is_none() {
                self.cursor.and_then(|c| {
                    let hit = cc_takeoff::cadgeom::hit_test(
                        &self.geom.items,
                        &json!({ "x": c[0], "y": c[1] }),
                        self.upx(crate::takeoffedit::HIT),
                    );
                    if hit.is_null() { None } else { Some(jv::to_string(hit.get("id"))) }
                })
            } else {
                None
            };
            for it in &self.geom.items {
                let id = jv::to_string(it.get("id"));
                let selected = self.geom.sel.iter().any(|s| *s == id);
                let hover = !selected && hit_id.as_deref() == Some(id.as_str());
                if !selected && !hover {
                    continue;
                }
                let pts = cc_takeoff::model::pts_of(it.get("pts"));
                let holes = cc_takeoff::model::holes_of(it.get("holes"));
                let closed = it.get("closed").is_some_and(|v| jv::truthy(Some(v)));
                let col = if hover { color.gamma_multiply(0.55) } else { color };
                let stroke = if hover { egui::Stroke::new(2.0, col) } else { egui::Stroke::new(3.0, col) };
                if selected && closed && holes.is_empty() && cc_takeoff::geom::is_convex(&cc_takeoff::geom::flatten(&pts, true)) {
                    let mut fill = path(&pts, true);
                    fill.pop();
                    if fill.len() >= 3 {
                        painter.add(egui::Shape::convex_polygon(fill, color.gamma_multiply(0.18), egui::Stroke::NONE));
                    }
                }
                painter.add(egui::Shape::line(path(&pts, closed), stroke));
                for h in &holes {
                    painter.add(egui::Shape::line(path(h, true), stroke));
                }
            }
        }
        // the Path tool's overlay (pick-ui.js drawPick): the hover candidates (dashed; the hot one wide), the picked
        // paths (solid, 85 %, with their vertices and the bridged gaps ringed) and the tolerance at the pointer
        if self.tool == "path"
            && let Some(ix) = self.path_ix.clone()
        {
            let action = Color32::from_rgb(0x1e, 0x48, 0xc8);
            let flag = Color32::from_rgb(0xff, 0x7f, 0x0e);
            let layer = Color32::from_rgb(0x5b, 0x66, 0x73);
            let tol_r = (self.path.gap / self.px.max(1e-9)).max(3.0) as f32;
            let pts_of = |path: &cc_takeoff::pickpath::Path| -> Vec<P> { cc_takeoff::pickpath::path_points(path, &ix) };
            if self.path.staged.is_empty() || self.path_shift {
                let hot_i = self.path.hi.min(self.path.hover.len().saturating_sub(1));
                for (i, c) in self.path.hover.iter().enumerate() {
                    let hot = i == hot_i;
                    let mut pts: Vec<Pos2> = pts_of(c).iter().map(|p| at(p.x, p.y)).collect();
                    if c.closed
                        && let Some(f) = pts.first().copied()
                    {
                        pts.push(f);
                    }
                    let stroke = egui::Stroke::new(
                        if hot { 3.0 } else { 1.5 },
                        if hot { action.gamma_multiply(0.8) } else { action.gamma_multiply(0.3) },
                    );
                    painter.extend(egui::Shape::dashed_line(&pts, stroke, if hot { 8.0 } else { 3.0 }, if hot { 5.0 } else { 4.0 }));
                }
                if let Some(hot) = self.path.hover.get(hot_i)
                    && !hot.closed
                {
                    let pts = pts_of(hot);
                    for p in [pts.first(), pts.last()].into_iter().flatten() {
                        painter.circle_stroke(at(p.x, p.y), tol_r, egui::Stroke::new(1.0, action.gamma_multiply(0.9)));
                    }
                }
            }
            for e in &self.path.staged {
                let p3 = pts_of(&e.path);
                let mut marks: Vec<Pos2> = p3.iter().map(|p| at(p.x, p.y)).collect();
                if e.kind == "loop" && cc_takeoff::geom::is_convex(&p3) && marks.len() >= 3 {
                    painter.add(egui::Shape::convex_polygon(marks.clone(), action.gamma_multiply(0.16), egui::Stroke::NONE));
                }
                if e.path.closed
                    && let Some(f) = marks.first().copied()
                {
                    marks.push(f);
                }
                painter.add(egui::Shape::line(marks, egui::Stroke::new(4.0, action.gamma_multiply(0.85))));
                if p3.len() <= 300 {
                    for p in &p3 {
                        let s = at(p.x, p.y);
                        painter.rect_filled(egui::Rect::from_min_size(s - egui::vec2(2.5, 2.5), egui::vec2(5.0, 5.0)), 0.0, action);
                    }
                }
                for g in &e.path.gaps {
                    painter.circle_stroke(at(g.x, g.y), tol_r, egui::Stroke::new(2.0, flag));
                }
            }
            if let Some(c) = self.cursor {
                painter.circle_stroke(at(c[0], c[1]), tol_r, egui::Stroke::new(1.0, layer.gamma_multiply(0.8)));
            }
        }
        let drag = self.drag.as_ref().filter(|d| d.moved);
        for m0 in self.tk.marks() {
            if m0.get("sheet").and_then(Value::as_str) != Some(sheet) {
                continue;
            }
            let id = m0.get("id").and_then(Value::as_str).unwrap_or("");
            let item = m0.get("item").and_then(Value::as_str).unwrap_or("");
            if self.tk.item(item).is_none() {
                continue;
            }
            let kind = m0.get("kind").and_then(Value::as_str).unwrap_or("");
            let (gp, holes) = match drag.filter(|d| d.id == id) {
                Some(d) => (d.pts.clone(), d.holes.clone()),
                None => (cc_takeoff::model::pts_of(m0.get("pts")), cc_takeoff::model::holes_of(m0.get("holes"))),
            };
            let selected = self.is_sel(id);
            // marks in another bid area than the current one are dimmed, as 0.5 does
            let dim = self.cur_area.as_deref().is_some_and(|a| m0.get("area").and_then(Value::as_str) != Some(a));
            let c = if dim { color_of(item).gamma_multiply(0.22) } else { color_of(item) };
            if m0.get("flag").is_some_and(|f| !f.is_null() && f.as_bool() != Some(false)) {
                // T13: the drawing changed under it in the revision — an orange halo until checked
                let fc = Color32::from_rgb(0xff, 0x7f, 0x0e).gamma_multiply(0.9);
                if kind == "count" {
                    if let Some(p) = gp.first() {
                        painter.circle_stroke(at(p.x, p.y), 12.0, egui::Stroke::new(9.0, fc));
                    }
                } else {
                    for r in std::iter::once(&gp).chain(if kind == "area" { holes.iter() } else { [].iter() }) {
                        painter.add(egui::Shape::dashed_line(&path(r, kind == "area"), egui::Stroke::new(9.0, fc), 8.0, 6.0));
                    }
                }
            }
            match kind {
                "count" => {
                    if let Some(p) = gp.first() {
                        painter.circle(at(p.x, p.y), if selected { 7.5 } else { 6.0 }, c, egui::Stroke::new(1.5, Color32::WHITE));
                    }
                }
                "area" => {
                    let backout = self.tk.item(item).is_some_and(|it| it.get("backout") == Some(&Value::Bool(true)));
                    if holes.is_empty() && cc_takeoff::geom::is_convex(&cc_takeoff::geom::flatten(&gp, true)) {
                        let mut fill = path(&gp, true);
                        fill.pop();
                        if fill.len() >= 3 {
                            let a = if dim {
                                0.06
                            } else if backout {
                                0.1
                            } else {
                                0.2
                            };
                            painter.add(egui::Shape::convex_polygon(fill, color_of(item).gamma_multiply(a), egui::Stroke::NONE));
                        }
                    }
                    for r in std::iter::once(&gp).chain(holes.iter()) {
                        let line = path(r, true);
                        let w = if selected { 3.5 } else { 2.0 };
                        if backout {
                            painter.add(egui::Shape::dashed_line(&line, egui::Stroke::new(w, c), 4.0, 4.0));
                        } else {
                            painter.add(egui::Shape::line(line, egui::Stroke::new(w, c)));
                        }
                    }
                }
                _ => {
                    let ded: Vec<f64> = m0
                        .get("deducts")
                        .and_then(Value::as_array)
                        .map(|l| l.iter().filter_map(Value::as_f64).collect())
                        .unwrap_or_default();
                    let w = if selected { 4.0 } else { 2.5 };
                    #[allow(clippy::cast_precision_loss)]
                    for sp in cc_takeoff::geom::spans(&gp, &|i| ded.contains(&(i as f64))) {
                        let line = path(&sp.pts, false);
                        if sp.deduct {
                            painter.add(egui::Shape::dashed_line(&line, egui::Stroke::new(w * 0.6, c), 7.0, 5.0));
                        } else {
                            painter.add(egui::Shape::line(line, egui::Stroke::new(w, c)));
                        }
                    }
                }
            }
        }
        self.draw_notes(painter, sheet, at);
        self.draw_groups(painter, sheet, at);
        let square = |p: &P, hs: f32| {
            let r = egui::Rect::from_center_size(at(p.x, p.y), egui::vec2(2.0 * hs, 2.0 * hs));
            painter.rect_filled(r, 0.0, Color32::WHITE);
            painter.rect_stroke(r, 0.0, egui::Stroke::new(1.5, action), egui::StrokeKind::Middle);
        };
        if !self.sel_more.is_empty() {
            // several selected: a small square on every corner, no handles to drag
            for id in self.sel_ids() {
                let Some(m) = self.tk.mark(&id).filter(|m| m.get("sheet").and_then(Value::as_str) == Some(sheet)) else { continue };
                for p in cc_takeoff::model::pts_of(m.get("pts")).iter().chain(cc_takeoff::model::holes_of(m.get("holes")).iter().flatten())
                {
                    square(p, 3.0);
                }
            }
        } else if let Some(m) =
            self.sel.as_deref().and_then(|i| self.tk.mark(i)).filter(|m| m.get("sheet").and_then(Value::as_str) == Some(sheet))
        {
            // the selected mark: corner handles, its measurements, a round handle in the middle of each arc
            let id = m.get("id").and_then(Value::as_str).unwrap_or("");
            let mut mm = m.clone();
            if let (Some(d), Value::Object(o)) = (drag.filter(|d| d.id == id), &mut mm) {
                o.insert("pts".into(), Value::Array(d.pts.iter().map(pt_json).collect()));
                o.insert("holes".into(), Value::Array(d.holes.iter().map(|h| Value::Array(h.iter().map(pt_json).collect())).collect()));
            }
            let gp = cc_takeoff::model::pts_of(mm.get("pts"));
            let holes = cc_takeoff::model::holes_of(mm.get("holes"));
            for p in gp.iter().chain(holes.iter().flatten()) {
                square(p, 4.0);
            }
            let item = mm.get("item").and_then(Value::as_str).unwrap_or("");
            if let Some(fpu) = self.ft_per_unit(sheet) {
                let tag = |q: Pos2, text: &str| {
                    let font = egui::FontId::proportional(12.0);
                    let g = painter.layout_no_wrap(text.to_string(), font, ink);
                    let r = egui::Rect::from_center_size(q, egui::vec2(g.size().x + 10.0, 18.0));
                    painter.rect_filled(r, 0.0, Color32::WHITE);
                    painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, ink), egui::StrokeKind::Inside);
                    painter.galley(q - g.size() / 2.0, g, ink);
                };
                match cc_takeoff::model::measure_mark(&mm, fpu, self.tk.item(item)) {
                    Some(cc_takeoff::model::Measure::Linear { sloped_ft, .. }) => {
                        for (i, w) in gp.windows(2).enumerate() {
                            let (Some(a), Some(z)) = (w.first(), w.get(1)) else { continue };
                            let (sa, sz) = (at(a.x, a.y), at(z.x, z.y));
                            if sa.distance(sz) < 40.0 {
                                continue;
                            }
                            let mid = crate::takeoffedit::seg_mid(a, z);
                            let mut q = at(mid.x, mid.y);
                            if a.has_b() {
                                let v = q - (sa + (sz - sa) / 2.0);
                                if v.length() > 1e-6 {
                                    q += v.normalized() * 18.0;
                                }
                            }
                            tag(q, &ft_in(sloped_ft.get(i).copied().unwrap_or(0.0)));
                        }
                    }
                    Some(cc_takeoff::model::Measure::Area { area_sqft, .. }) => {
                        let c = cc_takeoff::geom::centroid(&gp);
                        tag(at(c.x, c.y), &format!("{} SF", cc_takeoff::units::fixed(area_sqft, 2)));
                    }
                    _ => {}
                }
            }
            for h in crate::takeoffedit::arc_handles(&mm) {
                painter.circle(at(h.at.x, h.at.y), 5.0, Color32::WHITE, egui::Stroke::new(1.5, action));
            }
        }
        // the draft
        if !self.pts.is_empty() {
            let kind = self.tool_kind().unwrap_or_default();
            let hole = matches!(kind.as_str(), "cutout" | "cutcircle");
            let c = if hole { ink } else { self.item.as_deref().map_or(ink, color_of) };
            let stroke = egui::Stroke::new(2.0, c);
            if matches!(kind.as_str(), "circle" | "cutcircle") {
                if let (Some(c0), Some(cur)) = (self.pts.first(), self.cursor) {
                    let r = (cur[0] - c0.x).hypot(cur[1] - c0.y);
                    let ring = [P::arc(c0.x + r, c0.y, 1.0), P::arc(c0.x - r, c0.y, 1.0)];
                    painter.add(egui::Shape::line(path(&ring, true), stroke));
                    painter.add(egui::Shape::dashed_line(&[at(c0.x, c0.y), at(cur[0], cur[1])], stroke, 6.0, 4.0));
                }
            } else {
                let pts = self.preview_pts();
                let n = self.pts.len();
                let drawn = pts.get(..n).unwrap_or(&pts);
                if kind == "linear" && !self.ded.is_empty() {
                    for sp in cc_takeoff::geom::spans(drawn, &|i| self.ded.contains(&i)) {
                        let line = path(&sp.pts, false);
                        if sp.deduct {
                            painter.add(egui::Shape::dashed_line(&line, egui::Stroke::new(1.2, c), 7.0, 5.0));
                        } else {
                            painter.add(egui::Shape::line(line, stroke));
                        }
                    }
                } else {
                    painter.add(egui::Shape::line(path(drawn, false), stroke));
                }
                if self.cursor.is_some() && pts.len() >= 2 {
                    let tail = pts.get(pts.len() - 2..).unwrap_or(&[]);
                    painter.add(egui::Shape::dashed_line(&path(tail, false), stroke, 6.0, 4.0));
                }
                if let Some(m) = self.mid {
                    painter.circle_stroke(at(m.x, m.y), 4.0, stroke);
                }
            }
            for p in &self.pts {
                painter.rect_filled(egui::Rect::from_center_size(at(p.x, p.y), egui::vec2(6.0, 6.0)), 0.0, c);
            }
            if matches!(kind.as_str(), "area" | "cutout")
                && self.pts.len() >= 3
                && let Some(f) = self.pts.first()
            {
                painter.circle_stroke(at(f.x, f.y), 9.0, egui::Stroke::new(1.0, c));
            }
        }
        if let Some((a, b)) = self.ac_box {
            let r = egui::Rect::from_two_pos(at(a[0], a[1]), at(b[0], b[1]));
            let stroke = egui::Stroke::new(1.5, Color32::from_rgb(0x2f, 0x6f, 0xde));
            let ring = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.add(egui::Shape::dashed_line(&ring, stroke, 5.0, 3.0));
        }
        if let Some((a, b)) = self.ca_box {
            let r = egui::Rect::from_two_pos(at(a[0], a[1]), at(b[0], b[1]));
            let stroke = egui::Stroke::new(1.5, Color32::from_rgb(0x2f, 0x6f, 0xde));
            let ring = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.add(egui::Shape::dashed_line(&ring, stroke, 5.0, 3.0));
        }
        // Count everything's finds on this sheet (countall-ui.js `draw`): a filled box in the matching item's colour,
        // or a dashed grey one when the person turned it off
        if let Some(ca) = self.ca.as_ref().filter(|ca| ca.phase == crate::countall_ui::Phase::Results) {
            for h in &ca.kept {
                if h.get("sheet").and_then(Value::as_str) != Some(sheet) {
                    continue;
                }
                let (x, y, w, hh) = (
                    h.get("x").and_then(Value::as_f64).unwrap_or(0.0),
                    h.get("y").and_then(Value::as_f64).unwrap_or(0.0),
                    h.get("w").and_then(Value::as_f64).unwrap_or(0.0),
                    h.get("h").and_then(Value::as_f64).unwrap_or(0.0),
                );
                let ring: Vec<Pos2> = [(x, y), (x + w, y), (x + w, y + hh), (x, y + hh), (x, y)].iter().map(|q| at(q.0, q.1)).collect();
                let off = ca.off.contains(&crate::countall_ui::hit_key(h));
                if off {
                    painter.add(egui::Shape::dashed_line(&ring, egui::Stroke::new(1.5, Color32::from_rgb(0x80, 0x80, 0x80)), 4.0, 3.0));
                } else {
                    let entry_id = h.get("entry").and_then(Value::as_str).unwrap_or("");
                    let name = ca.name_of(entry_id);
                    let item = self
                        .tk
                        .items()
                        .iter()
                        .find(|it| it.get("name").and_then(Value::as_str).is_some_and(|n| n.eq_ignore_ascii_case(&name)));
                    let col = item
                        .and_then(|it| it.get("color"))
                        .and_then(Value::as_str)
                        .and_then(|c| crate::pdfview::hex_color(c, 1.0))
                        .unwrap_or(action);
                    if ring.len() >= 4 {
                        painter.add(egui::Shape::convex_polygon(ring[..4].to_vec(), col.gamma_multiply(0.15), egui::Stroke::NONE));
                    }
                    painter.add(egui::Shape::line(ring, egui::Stroke::new(2.0, col)));
                }
            }
        }
        if let Some(ac) = self.ac.as_ref() {
            let c = color_of(&ac.item);
            for i in ac.visible() {
                let Some(m) = ac.matches.get(i) else { continue };
                // a learned symbol's search has matches on several sheets (learn-ui.js `c.sheet !== ST.cur.key`)
                if m.sheet != sheet {
                    continue;
                }
                let mut ring: Vec<Pos2> = m.corners.iter().map(|q| at(q[0], q[1])).collect();
                if let Some(f) = ring.first().copied() {
                    ring.push(f);
                }
                if m.rejected {
                    painter.add(egui::Shape::dashed_line(&ring, egui::Stroke::new(1.0, Color32::GRAY), 4.0, 3.0));
                } else {
                    painter.add(egui::Shape::line(ring, egui::Stroke::new(2.0, c)));
                }
            }
        }
        self.draw_paste(painter, at);
    }

    /// The run or outline being drawn, with the pending arc (or straight segment) to the pointer (previewPts).
    pub(crate) fn preview_pts(&self) -> Vec<P> {
        let mut pts = self.pts.clone();
        let (Some(cur), Some(last)) = (self.cursor, pts.last().copied()) else { return pts };
        let c = P::new(cur[0], cur[1]);
        if let Some(m) = self.mid {
            let b = cc_takeoff::geom::bulge_through(&last, &m, &c);
            if b != 0.0
                && let Some(l) = pts.last_mut()
            {
                l.b = b;
            }
        }
        if let Some(id) = self.arc_pending() {
            let got = self.arc_got.clone();
            if let Some(seg) = crate::markuparc::tkarc::preview(&id, &last, &got, &c, self.arc_sign) {
                if let Some(l) = pts.last_mut() {
                    l.b = seg.b;
                }
                pts.push(seg.end);
                return pts;
            }
        }
        pts.push(c);
        pts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_made_safe_as_the_js_does() {
        assert_eq!(safe_name("A/B: c*?  d"), "A B c d");
        assert_eq!(safe_name("  "), "Takeoff");
        assert_eq!(strip_pdf("Plans.PDF"), "Plans");
        assert_eq!(strip_pdf("pdf"), "pdf");
        assert_eq!(iso_time(0.0), "1970-01-01T00:00:00.000Z");
    }

    #[test]
    fn exports_need_items_and_are_named_from_the_takeoff() {
        let mut m = TakeoffMode::new("abc");
        m.add_file("abc", "Kitchen.pdf", 10, 1);
        assert_eq!(m.sheet_label("abc:0"), "Kitchen, page 1");
        assert_eq!(m.export_file("csv", "abc", &[], "Kitchen.pdf", 0.0, cc_clock::Zone::Utc).unwrap_err(), t("export.empty"));
        m.add_item("Outlets", "count");
        let (name, bytes) = m.export_file("csv", "abc", &[], "Kitchen.pdf", 0.0, cc_clock::Zone::Utc).unwrap();
        assert!(name.ends_with(".csv"));
        assert!(bytes.starts_with("\u{feff}".as_bytes()));
        let (name, bytes) = m.export_file("xlsx", "abc", &[], "Kitchen.pdf", 0.0, cc_clock::Zone::Utc).unwrap();
        assert!(name.ends_with(".xlsx") && bytes.starts_with(b"PK"));
        let (name, bytes) = m.export_file("project", "abc", &[], "Kitchen.pdf", 0.0, cc_clock::Zone::Utc).unwrap();
        assert!(name.ends_with(".takeoff.json"));
        let back: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(back["items"].as_array().map(Vec::len), Some(1));
        assert!(m.export_file("nope", "abc", &[], "", 0.0, cc_clock::Zone::Utc).is_err());
    }

    #[test]
    fn counts_and_lengths_on_a_scaled_sheet() {
        let mut m = TakeoffMode::new("abc");
        let sheet = m.sheet(0);
        // 1/4" = 1'-0": 72 PDF units an inch, so 18 units are a foot
        m.set_preset(&sheet, "a1/4", 1.0);
        let fpu = m.ft_per_unit(&sheet).unwrap();
        assert!((fpu * 18.0 - 1.0).abs() < 1e-12, "{fpu}");
        m.add_item("Outlets", "count");
        m.click(&sheet, [10.0, 10.0]);
        m.click(&sheet, [20.0, 10.0]);
        let walls = m.add_item("Walls", "linear").unwrap();
        m.click(&sheet, [0.0, 0.0]);
        m.click(&sheet, [180.0, 0.0]);
        m.finish(&sheet);
        let q = quantities(&m.tk.state, &QOpts::default());
        assert_eq!(m.tk.marks().len(), 3);
        assert!((q.get(&walls).unwrap().tot.length_ft - 10.0).abs() < 1e-9);
        assert!(m.tk.undo().is_some());
        assert_eq!(m.tk.marks().len(), 2);
    }
}
