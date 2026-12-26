//! `tasks-ui.js` of 0.16.0 — the parts the Tasks and Notes tabs and the Compare tab's plain changes list add over
//! `cc_markup::{redline,permit,progress,hazop,voice,changes}` (MRK-008):
//!
//!   - Tasks tab details: Redline to revision (export the open markups as a `.redline.json` and load the drafter's
//!     answers file), Permit review comments (BimCraft's `01-review-comments.csv` → Open notes down the left margin),
//!     HAZOP node boxes (CadCraft's `cadcraft-hazop-markers` file → rectangle markups at the printed scale) and Site
//!     progress (CivilCraft's survey rows → notes, the ones off the plan Open);
//!   - Notes tab: voice notes (recording only, no transcript) and pinned decisions with the notes list, its rows and
//!     Play; the decision form and the earlier-decision picker;
//!   - Compare tab: "List the changes" (`changesBetween`: the first and last open files paired by sheet number, the
//!     plain list as text, Copy the list and CSV).
//!
//! Commands (pdfcmd.rs): `markup.redline` (export[:REV] | answers:PATH), `markup.permit` PATH, `markup.progress` PATH,
//! `markup.hazop` PATH, `markup.voice` PATH, `markup.decision` TEXT, `markup.changes`.
//!
//! Spec gaps: the egui shell has no microphone capture (`MediaRecorder`/`getUserMedia`), so "Record a voice note" opens
//! the host's picker for an audio file and imports its bytes as the recording (the length is read from WAV, Ogg/Opus,
//! WebM or MP4 when the container says it, else estimated at the 24 kbit/s default); it has no audio playback either,
//! so Play hands the recording's bytes to the host's save as `<id>.<ext>` and says `notes.noplay` (the JS plays it in
//! an `Audio` element). The Notes tab's `pnotes` block (the notes-ui slice) is not part of this slice.

use cc_markup::changes::{changes_csv_rows, changes_text, describe_changes};
use cc_markup::csv::Cell;
use cc_markup::hazop::{hazop_markers, markers_from_json};
use cc_markup::i18n::{Fill, t, t0};
use cc_markup::js::slice16;
use cc_markup::model::StoreError;
use cc_markup::permit::{comments_from_csv, permit_notes};
use cc_markup::progress::{progress_from_json, progress_notes};
use cc_markup::redline::{apply_answers, build_redline, redline_file_name};
use cc_markup::slip::{SlipSheet, match_sheets};
use cc_markup::uiutil::short_date;
use cc_markup::vecdiff::diff_segments;
use cc_markup::voice::{add_decision, pinned, voice_from_bytes};
use egui::RichText;
use serde_json::{Map, Value, json};

use crate::pdfview::PdfView;
use crate::theme::Tokens;

/// `skey(v)`: the catalog's state key ("Decided" → "decided").
fn skey(v: &str) -> String {
    v.to_lowercase().replace(' ', "_")
}

fn truthy(v: Option<&Value>) -> bool {
    cc_markup::js::truthy(v)
}

/// The store's error text as the JS throws it (`Error.message`).
fn store_err(e: StoreError) -> String {
    match e {
        StoreError::Type(s) => s,
        StoreError::Duplicate => "duplicate markup id".to_string(),
    }
}

/// `JSON.stringify(v, null, 1)`: `stringify_pretty`'s two spaces re-indented to one (as `issuelog::history_json`).
fn pretty1(v: &Value) -> String {
    cc_markup::json::stringify_pretty(v)
        .split('\n')
        .map(|l| {
            let n = l.chars().take_while(|c| *c == ' ').count();
            format!("{}{}", " ".repeat(n / 2), &l[n..])
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The Notes-tab tools' state: the status lines, the redline revision field, the HAZOP print scale and the decision
/// form (`tasks-ui.js`'s `ui.rlRev`, `ui.rlStatus`, `pmStatus`, `pgStatus`, `hzStatus`, `hzScale`, `nStatus`, `decForm`).
#[derive(Debug, Clone)]
pub struct NotesToolsState {
    /// the revision the open markups are against (`data-redline-rev`)
    pub redline_rev: String,
    pub redline_status: String,
    pub permit_status: String,
    pub progress_status: String,
    pub hazop_status: String,
    /// the HAZOP print scale, as typed (`data-hazop-scale`, "1" at start)
    pub hazop_scale: String,
    pub notes_status: String,
    /// the decision form is shown
    pub decision_open: bool,
    pub decision_text: String,
    /// the earlier decision this one replaces ("" = nothing)
    pub decision_supersedes: String,
}

impl Default for NotesToolsState {
    fn default() -> Self {
        NotesToolsState {
            redline_rev: String::new(),
            redline_status: String::new(),
            permit_status: String::new(),
            progress_status: String::new(),
            hazop_status: String::new(),
            hazop_scale: "1".to_string(),
            notes_status: String::new(),
            decision_open: false,
            decision_text: String::new(),
            decision_supersedes: String::new(),
        }
    }
}

/// The open sheet as these tools want it: its key, its view box and its title.
struct CurSheet {
    key: String,
    view: [f64; 4],
    title: String,
}

/// One action the Notes tab's widgets raised.
enum NoteAct {
    Jump(String),
    Play(String),
    DecisionSave,
    DecisionToggle,
    DecisionCancel,
    Pick(&'static str),
}

/// One action the Tasks tab's tool sections raised.
enum ToolAct {
    RedlineExport,
    Pick(&'static str),
}

// ---- audio length from the recording's container ----

/// The MIME type of a picked recording from its extension (unknown → `audio/webm`, as the JS's `|| 'audio/webm'`).
fn voice_mime(name: &str) -> String {
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e).to_ascii_lowercase();
    match ext.as_str() {
        "wav" => "audio/wav",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "mp4" | "m4a" => "audio/mp4",
        _ => "audio/webm",
    }
    .to_string()
}

/// Seconds of a recording in its container, or the bit-rate estimate when the container does not say (live WebM
/// recordings carry no Duration).
fn audio_seconds(name: &str, bytes: &[u8]) -> f64 {
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e).to_ascii_lowercase();
    let probed = match ext.as_str() {
        "wav" => wav_seconds(bytes),
        "ogg" | "oga" | "opus" => ogg_seconds(bytes),
        "webm" => webm_seconds(bytes),
        "mp4" | "m4a" => mp4_seconds(bytes),
        _ => None,
    };
    probed.filter(|d| d.is_finite() && *d > 0.0).unwrap_or_else(|| bytes.len() as f64 * 8.0 / cc_markup::voice::VOICE_BITS_PER_SECOND)
}

/// A RIFF/WAVE file: the data chunk's bytes over the format's byte rate.
fn wav_seconds(b: &[u8]) -> Option<f64> {
    if b.len() < 12 || b.get(0..4) != Some(b"RIFF") || b.get(8..12) != Some(b"WAVE") {
        return None;
    }
    let mut i = 12usize;
    let mut byte_rate = 0u32;
    let mut data = 0u64;
    while i + 8 <= b.len() {
        let id = b.get(i..i + 4)?;
        let size = u32::from_le_bytes(b.get(i + 4..i + 8)?.try_into().ok()?) as usize;
        let body = i + 8;
        if id == b"fmt " && body + 12 <= b.len() {
            byte_rate = u32::from_le_bytes(b.get(body + 8..body + 12)?.try_into().ok()?);
        } else if id == b"data" {
            data = size.min(b.len().saturating_sub(body)) as u64;
        }
        i = body.saturating_add(size).saturating_add(size & 1);
    }
    if byte_rate == 0 || data == 0 { None } else { Some(data as f64 / f64::from(byte_rate)) }
}

fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).rev().find(|i| hay.get(*i..*i + needle.len()) == Some(needle))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|i| hay.get(*i..*i + needle.len()) == Some(needle))
}

/// Ogg/Opus: the last page's granule position (48 kHz samples) less the OpusHead pre-skip.
fn ogg_seconds(b: &[u8]) -> Option<f64> {
    let pos = rfind(b, b"OggS")?;
    let granule = i64::from_le_bytes(b.get(pos + 6..pos + 14)?.try_into().ok()?);
    if granule <= 0 {
        return None;
    }
    let head = find(b, b"OpusHead")?;
    let pre_skip = if head + 12 <= b.len() { i64::from(u16::from_le_bytes(b.get(head + 10..head + 12)?.try_into().ok()?)) } else { 0 };
    Some((granule - pre_skip).max(0) as f64 / 48_000.0)
}

/// EBML variable-length integer: `keep_marker` keeps the length bits (element ids), else strips them (sizes).
fn ebml_vint(b: &[u8], i: &mut usize, keep_marker: bool) -> Option<u64> {
    let first = *b.get(*i)?;
    if first == 0 {
        return None;
    }
    let len = (first.leading_zeros() as usize).saturating_add(1);
    if len > 8 || *i + len > b.len() {
        return None;
    }
    let mut v = if keep_marker { u64::from(first) } else { u64::from(first) & ((1u64 << (8 - len)) - 1) };
    for k in 1..len {
        v = (v << 8) | u64::from(*b.get(*i + k)?);
    }
    *i += len;
    Some(v)
}

/// The TimecodeScale and Duration of a WebM Info element: seconds = Duration × TimecodeScale / 1e9.
fn webm_info_fields(b: &[u8], mut i: usize, end: usize) -> Option<f64> {
    let mut scale = 1_000_000f64;
    let mut dur: Option<f64> = None;
    while i < end && i < b.len() {
        let id = ebml_vint(b, &mut i, true)?;
        let size = ebml_vint(b, &mut i, false)?;
        let body = i;
        let next = body.saturating_add(usize::try_from(size).ok()?);
        if id == 0x2AD7B1 && next <= b.len() && next > body {
            let mut v = 0u64;
            for k in body..next.min(body + 8) {
                v = (v << 8) | u64::from(*b.get(k)?);
            }
            if v > 0 {
                scale = v as f64;
            }
        } else if id == 0x4489 && next <= b.len() {
            let len = next - body;
            dur = match len {
                4 => Some(f64::from(f32::from_be_bytes(b.get(body..next)?.try_into().ok()?))),
                8 => Some(f64::from_be_bytes(b.get(body..next)?.try_into().ok()?)),
                _ => None,
            };
        }
        i = next;
    }
    dur.filter(|d| d.is_finite() && *d > 0.0).map(|d| d * scale / 1e9)
}

/// Walk a parent EBML element's children for `wanted` and return its payload range.
fn ebml_child(b: &[u8], mut i: usize, end: usize, wanted: u64) -> Option<(usize, usize)> {
    while i < end && i < b.len() {
        let id = ebml_vint(b, &mut i, true)?;
        let size = ebml_vint(b, &mut i, false)?;
        let body = i;
        if size == u64::MAX {
            return None;
        }
        let next = body.saturating_add(usize::try_from(size).ok()?).min(b.len());
        if id == wanted {
            return Some((body, next));
        }
        i = next;
    }
    None
}

/// WebM: the Segment's Info/Duration, when the file states one.
fn webm_seconds(b: &[u8]) -> Option<f64> {
    // Info sits near the start; no need to walk a whole recording
    let head = b.get(..b.len().min(1 << 20))?;
    let (seg_body, seg_end) = ebml_child(head, 0, head.len(), 0x1853_8067)?;
    let (info_body, info_end) = ebml_child(head, seg_body, seg_end, 0x1549_A966)?;
    webm_info_fields(head, info_body, info_end)
}

/// Find a top-level ISOBMFF box's payload range.
fn mp4_box(b: &[u8], mut i: usize, end: usize, want: &[u8; 4]) -> Option<(usize, usize)> {
    while i + 8 <= end {
        let size = u64::from(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?));
        let typ = b.get(i + 4..i + 8)?;
        let (hdr, size) = if size == 1 {
            (16u64, u64::from_be_bytes(b.get(i + 8..i + 16)?.try_into().ok()?))
        } else if size == 0 {
            (8u64, (end - i) as u64)
        } else {
            (8u64, size)
        };
        if size < hdr {
            return None;
        }
        let box_end = (i as u64 + size).min(end as u64) as usize;
        if typ == want {
            return Some((i + hdr as usize, box_end));
        }
        i = box_end;
    }
    None
}

/// MP4/M4A: the movie header's timescale and duration.
fn mp4_seconds(b: &[u8]) -> Option<f64> {
    let (moov, moov_end) = mp4_box(b, 0, b.len(), b"moov")?;
    let (mvhd, mvhd_end) = mp4_box(b, moov, moov_end, b"mvhd")?;
    let p = b.get(mvhd..mvhd_end)?;
    let version = *p.first()?;
    let (timescale, duration) = if version == 1 {
        (u32::from_be_bytes(p.get(20..24)?.try_into().ok()?), u64::from_be_bytes(p.get(24..32)?.try_into().ok()?))
    } else {
        (u32::from_be_bytes(p.get(12..16)?.try_into().ok()?), u64::from(u32::from_be_bytes(p.get(16..20)?.try_into().ok()?)))
    };
    if timescale == 0 || duration == 0 { None } else { Some(duration as f64 / f64::from(timescale)) }
}

impl PdfView {
    /// The open sheet's key, view box and title; None when nothing is open.
    fn cur_sheet(&self) -> Option<CurSheet> {
        let (view, _) = self.cur.page_views.get(self.page).copied()?;
        let key = self.sheet_key();
        let title = self.cur.info(&self.store, self.page).title;
        Some(CurSheet { key, view, title })
    }

    /// The middle of the open sheet's view (`centre()` in tasks-ui.js), for a voice note or a decision.
    fn cur_centre(&self) -> Option<(String, [f64; 2])> {
        let s = self.cur_sheet()?;
        Some((s.key, [(s.view[0] + s.view[2]) / 2.0, (s.view[1] + s.view[3]) / 2.0]))
    }

    /// All markups as the JS values the engines read.
    fn markup_values(&self) -> Vec<Value> {
        self.store.all().into_iter().map(cc_markup::json::markup_value).collect()
    }

    // ---- Redline (0.8 EG.19) ----

    /// The redline package for the open markups (`exportRedline` in list-export-ui.js): a `.redline.json` in the
    /// outbox, `redline.exported` with its item count; `redline.none` when no markup asks for something.
    pub fn redline_export(&mut self, all: bool) -> usize {
        self.tick();
        let now = self.store.env.now_iso();
        let revision = self.notestools.redline_rev.clone();
        let sheets: Vec<Value> = self
            .sheet_list()
            .into_iter()
            .map(|s| {
                let (w, h) = s.file.pages.get(s.index).map_or((0.0, 0.0), |p| (p.width, p.height));
                let (view, _) = s.file.page_views.get(s.index).copied().unwrap_or(([0.0, 0.0, w, h], 0.0));
                let mm = self.store.calibrations.get(&s.key).map_or(0.0, |c| c.mm_per_pt);
                json!({
                    "key": s.key, "sheetNo": s.info.sheet_no, "title": s.info.title, "view": view,
                    "file": s.file.name, "mmPerPt": mm,
                })
            })
            .collect();
        let markups = self.markup_values();
        let pkg =
            build_redline(&markups, &sheets, &self.set_name(), &revision, &self.tools.author, if all { "all" } else { "open" }, None, &now);
        let n = pkg.get("items").and_then(Value::as_array).map_or(0, Vec::len);
        if n == 0 {
            let text = t0("redline.none");
            self.notestools.redline_status = text.clone();
            self.tools.message = text;
            return 0;
        }
        let file = redline_file_name(&pkg);
        self.outbox.push((file, pretty1(&pkg).into_bytes()));
        let text = t("redline.exported", &[("n", Fill::N(n as f64))]);
        self.notestools.redline_status = text.clone();
        self.tools.message = text;
        n
    }

    /// `redline-answers`: read a redline answers file and set each answered markup's status and thread (one undo
    /// step); `redline.applied` with the applied and unknown counts, or `redline.bad` with why it was refused.
    pub fn redline_answers(&mut self, text: &str) {
        self.tick();
        let now = self.store.env.now_iso();
        let answers: Value = match serde_json::from_str(text) {
            Ok(v) => v,
            Err(e) => {
                self.notestools.redline_status = t("redline.bad", &[("error", Fill::S(e.to_string()))]);
                return;
            }
        };
        match apply_answers(&mut self.store, &answers, "CadCraft", &now) {
            Ok(r) => {
                let count = |k: &str| r.get(k).and_then(Value::as_array).map_or(0, Vec::len);
                self.notestools.redline_status =
                    t("redline.applied", &[("n", Fill::N(count("applied") as f64)), ("unknown", Fill::N(count("unknown") as f64))]);
            }
            Err(e) => self.notestools.redline_status = t("redline.bad", &[("error", Fill::S(e))]),
        }
    }

    // ---- Permit review comments (0.8 EG.44) ----

    /// `permit-import`: BimCraft's `01-review-comments.csv` → Open notes down the left margin of the open sheet, one
    /// undo step (`permit.undo`), `permit.done` + `permit.bad` for the skipped rows.
    pub fn import_permit_csv(&mut self, text: &str) {
        let Some(s) = self.cur_sheet() else {
            self.notestools.permit_status = t0("permit.no_sheet");
            return;
        };
        let r = comments_from_csv(text);
        let comments: Vec<Value> = r.get("comments").and_then(Value::as_array).cloned().unwrap_or_default();
        let bad = r.get("bad").and_then(Value::as_f64).unwrap_or(0.0);
        if comments.is_empty() {
            self.notestools.permit_status = t0("permit.none");
            return;
        }
        let words = json!({
            "fail": t0("permit.word.fail"), "heads-up": t0("permit.word.headsup"),
            "question": t0("permit.word.question"), "problem": t0("permit.word.problem"),
            "needs": t0("permit.word.needs"), "found": t0("permit.word.found"), "subject": t0("permit.subject"),
        });
        let fields = permit_notes(&comments, Some(s.key.as_str()), Some(s.view), &self.tools.author, 26.0, Some(&words));
        let label = t("permit.undo", &[("n", Fill::N(fields.len() as f64))]);
        match self.add_note_fields(&label, &fields) {
            Ok(()) => {
                let n = fields.len() as f64;
                let mut status = t("permit.done", &[("n", Fill::N(n)), ("sheet", Fill::S(s.title))]);
                if bad > 0.0 {
                    status.push(' ');
                    status.push_str(&t("permit.bad", &[("n", Fill::N(bad))]));
                }
                self.notestools.permit_status = status;
            }
            Err(e) => self.notestools.permit_status = t("permit.fail", &[("error", Fill::S(e))]),
        }
    }

    // ---- Site progress (0.8 EG.39) ----

    /// `progress-import`: CivilCraft's survey rows → one note per survey down the left margin (newest at the top),
    /// Open when something stands off the plan, one undo step (`progress.undo`).
    pub fn import_progress_json(&mut self, text: &str) {
        let Some(s) = self.cur_sheet() else {
            self.notestools.progress_status = t0("permit.no_sheet");
            return;
        };
        let r = progress_from_json(text);
        let rows: Vec<Value> = r.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
        let bad = r.get("bad").and_then(Value::as_f64).unwrap_or(0.0);
        if rows.is_empty() {
            self.notestools.progress_status = t0("progress.none");
            return;
        }
        let words = json!({
            "subject": t0("progress.subject"), "done": t0("progress.w.done"), "cut": t0("progress.w.cut"),
            "fill": t0("progress.w.fill"), "overCut": t0("progress.w.overcut"), "overFill": t0("progress.w.overfill"),
            "stockpile": t0("progress.w.stockpile"), "dig": t0("progress.w.dig"), "within": t0("progress.w.within"),
        });
        let fields = progress_notes(&rows, Some(s.key.as_str()), Some(s.view), &self.tools.author, Some(&words), 26.0);
        let label = t("progress.undo", &[("n", Fill::N(fields.len() as f64))]);
        match self.add_note_fields(&label, &fields) {
            Ok(()) => {
                let n = fields.len() as f64;
                let mut status = t("progress.done", &[("n", Fill::N(n)), ("sheet", Fill::S(s.title))]);
                if bad > 0.0 {
                    status.push(' ');
                    status.push_str(&t("permit.bad", &[("n", Fill::N(bad))]));
                }
                self.notestools.progress_status = status;
            }
            Err(e) => self.notestools.progress_status = t("permit.fail", &[("error", Fill::S(e))]),
        }
    }

    // ---- HAZOP node boxes (0.8 CH.14) ----

    /// `hazop-import`: CadCraft's `cadcraft-hazop-markers` file → one rectangle per node at the typed print scale,
    /// Open, one undo step (`hazop.undo`); nodes off the page are counted in the status.
    pub fn import_hazop_json(&mut self, text: &str) {
        let Some(s) = self.cur_sheet() else {
            self.notestools.hazop_status = t0("permit.no_sheet");
            return;
        };
        let r = markers_from_json(text);
        let nodes: Vec<Value> = r.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
        let bad = r.get("bad").and_then(Value::as_f64).unwrap_or(0.0);
        if nodes.is_empty() {
            self.notestools.hazop_status = t0("hazop.none");
            return;
        }
        // Number(String(value).replace(',', '.')): a comma decimal mark reads, anything else is not a number
        let typed = self.notestools.hazop_scale.replace(',', ".");
        let scale = typed.trim().parse::<f64>().unwrap_or(f64::NAN);
        if !(scale > 0.0) {
            self.notestools.hazop_status = t0("hazop.badscale");
            return;
        }
        let words = json!({
            "node": t0("hazop.w.node"), "equipment": t0("hazop.w.equipment"),
            "lines": t0("hazop.w.lines"), "subject": t0("hazop.subject"),
        });
        let res = hazop_markers(&nodes, Some(s.key.as_str()), Some(s.view), scale, &self.tools.author, Some(&words));
        let fields: Vec<Value> = res.get("fields").and_then(Value::as_array).cloned().unwrap_or_default();
        let outside = res.get("outside").and_then(Value::as_f64).unwrap_or(0.0);
        if fields.is_empty() {
            self.notestools.hazop_status = t("hazop.outside", &[("n", Fill::N(outside))]);
            return;
        }
        let label = t("hazop.undo", &[("n", Fill::N(fields.len() as f64))]);
        match self.add_note_fields(&label, &fields) {
            Ok(()) => {
                let n = fields.len() as f64;
                let mut status = t("hazop.done", &[("n", Fill::N(n)), ("sheet", Fill::S(s.title))]);
                if outside > 0.0 {
                    status.push(' ');
                    status.push_str(&t("hazop.outside", &[("n", Fill::N(outside))]));
                }
                if bad > 0.0 {
                    status.push(' ');
                    status.push_str(&t("permit.bad", &[("n", Fill::N(bad))]));
                }
                self.notestools.hazop_status = status;
            }
            Err(e) => self.notestools.hazop_status = t("permit.fail", &[("error", Fill::S(e))]),
        }
    }

    /// One undo step adding the markup fields an import made (`tx.add` for each field).
    fn add_note_fields(&mut self, label: &str, fields: &[Value]) -> Result<(), String> {
        let maps: Vec<Map<String, Value>> = fields.iter().filter_map(Value::as_object).cloned().collect();
        self.store
            .change(label, |tx| {
                for fm in &maps {
                    tx.add_fields(fm)?;
                }
                Ok(())
            })
            .map(|_| ())
            .map_err(store_err)
    }

    // ---- Notes: voice notes and decisions (0.8 EG.66) ----

    /// Add a picked recording as a voice note at the middle of the open sheet (recording only, no transcript): the
    /// bytes through `voice_from_bytes` (MIME from the extension, length from the container or the bit-rate estimate),
    /// one undo step `notes.undo.voice`, `notes.saved` or the refusal sentence.
    pub fn voice_add(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let Some((key, at)) = self.cur_centre() else {
            let s = t0("need.pdf");
            self.notestools.notes_status = s.clone();
            return Err(s);
        };
        self.tick();
        let now = self.store.env.now_iso();
        let mime = voice_mime(name);
        let dur = audio_seconds(name, bytes);
        let by = self.tools.author.clone();
        let v = match voice_from_bytes(bytes, &mime, dur, &by, &now) {
            Ok(v) => v,
            Err(e) => {
                self.notestools.notes_status = e.clone();
                return Err(e);
            }
        };
        let fields = json!({
            "sheet": key, "type": "note", "pts": [at], "text": t0("notes.voice.caption"),
            "subject": t0("notes.voice.subject"), "author": by,
        });
        let fm = fields.as_object().cloned().unwrap_or_default();
        let label = t0("notes.undo.voice");
        let voice_patch = v.clone();
        // the note is made from the fields, then its `voice` goes into the markup's extras as tx.add({... voice}) keeps it
        match self.store.change(&label, |tx| {
            let m = tx.add_fields(&fm)?;
            let mut patch = Map::new();
            patch.insert("voice".into(), voice_patch.clone());
            tx.update(&m.id, &patch, true);
            Ok(())
        }) {
            Ok(()) => {
                let saved = v.get("dur").and_then(Value::as_f64).unwrap_or(dur);
                self.notestools.notes_status = t("notes.saved", &[("s", Fill::N(saved))]);
                Ok(())
            }
            Err(e) => {
                let s = store_err(e);
                self.notestools.notes_status = s.clone();
                Err(s)
            }
        }
    }

    /// `playBack`: the egui shell has no audio playback, so the recording's bytes go to the host's save as
    /// `<id>.<ext>` and the status says `notes.noplay`.
    pub fn voice_play(&mut self, id: &str) {
        let Some(m) = self.store.get(id) else { return };
        let Some(v) = m.extra.get("voice") else { return };
        let mime = v.get("mime").and_then(Value::as_str).unwrap_or("audio/webm");
        let ext = match mime {
            "audio/wav" => "wav",
            "audio/ogg" => "ogg",
            "audio/mp4" => "m4a",
            _ => "webm",
        };
        let data = v.get("data").and_then(Value::as_str).unwrap_or("");
        let bytes = cc_markup::imagestamp::b64_decode(data);
        self.outbox.push((format!("{id}.{ext}"), bytes));
        self.notestools.notes_status = t0("notes.noplay");
    }

    /// `saveDecision`: pin the decision form's words at the middle of the open sheet, optionally replacing an earlier
    /// decision (which becomes Superseded). `notes.pinned` on success; the refusal in the status and the error.
    pub fn decision_save(&mut self) -> Result<(), String> {
        let Some((key, at)) = self.cur_centre() else {
            let s = t0("need.pdf");
            self.notestools.notes_status = s.clone();
            return Err(s);
        };
        self.tick();
        let now = self.store.env.now_iso();
        let fields = json!({
            "sheet": key, "at": at, "text": self.notestools.decision_text.clone(),
            "by": self.tools.author.clone(), "supersedes": self.notestools.decision_supersedes.clone(),
        });
        match add_decision(&mut self.store, &fields, &now) {
            Ok(_) => {
                self.notestools.decision_open = false;
                self.notestools.decision_text.clear();
                self.notestools.decision_supersedes.clear();
                self.notestools.notes_status = t0("notes.pinned");
                Ok(())
            }
            Err(e) => {
                let s = store_err(e);
                self.notestools.notes_status = s.clone();
                Err(s)
            }
        }
    }

    /// The earlier decisions a new one may replace: (markup id, the decision's words cut to 60).
    fn live_decisions(&self) -> Vec<(String, String)> {
        let all = self.markup_values();
        pinned(&all)
            .into_iter()
            .filter(|m| {
                m.get("decision").and_then(Value::as_object).is_some_and(|d| d.get("state").and_then(Value::as_str) == Some("Decided"))
            })
            .filter_map(|m| {
                let id = m.get("id").and_then(Value::as_str)?.to_string();
                let text = m.get("decision").and_then(|d| d.get("text")).and_then(Value::as_str).unwrap_or("");
                Some((id, slice16(text, 60)))
            })
            .collect()
    }

    // ---- Changes list (0.8 EG.65) ----

    /// Sheet facts for `match_sheets` (`sheetFacts` in slip-ui.js).
    fn changes_sheet_facts(&self, id: &str) -> Vec<SlipSheet> {
        let files = self.files();
        let fi = files.iter().position(|f| f.id == id).map_or(-1.0, |i| i as f64);
        self.sheet_list()
            .into_iter()
            .filter(|s| s.file.id == id)
            .map(|s| {
                let (w, h) = s.file.pages.get(s.index).map_or((0.0, 0.0), |p| (p.width, p.height));
                let (view, rotate) = s.file.page_views.get(s.index).copied().unwrap_or(([0.0, 0.0, w, h], 0.0));
                SlipSheet { key: s.key, no: s.info.sheet_no, file: fi, page: s.index as f64, width: w, height: h, view, rotate }
            })
            .collect()
    }

    /// A sheet's words as `page.getTextContent()` items: `{str, x, y}` for each non-blank run.
    fn words_of(&self, key: &str) -> Vec<Value> {
        let Some((f, i)) = self.locate(key) else { return Vec::new() };
        let Ok(doc) = cc_io_markup::jsdoc::JsDoc::open(&f.bytes) else { return Vec::new() };
        cc_io_markup::text::text_content(&doc, i)
            .into_iter()
            .filter(|it| !it.str.trim().is_empty())
            .map(|it| json!({ "str": it.str, "x": it.transform[4], "y": it.transform[5] }))
            .collect()
    }

    /// `changesBetween({})`: the first and last open files paired by sheet number (or page order), the changed lines
    /// diffed per pair, `describe_changes` for the list and `changes_text` for its words. Stored in `cmp.changes`,
    /// `cmp.changes_text`. An error says why (fewer than two files, name two different files).
    pub fn changes_between(&mut self) -> Result<Value, String> {
        self.tick();
        let files = self.files();
        if files.len() < 2 {
            return Err("Open two plan sets (two PDF files) to compare them.".to_string());
        }
        let (old_id, new_id) = (files[0].id.clone(), files[files.len() - 1].id.clone());
        let (old_name, new_name) = (files[0].name.clone(), files[files.len() - 1].name.clone());
        if old_id == new_id {
            return Err("Name two different open files (the earlier and the later revision).".to_string());
        }
        let pairs_found = match_sheets(&self.changes_sheet_facts(&old_id), &self.changes_sheet_facts(&new_id));
        let mut pairs: Vec<Value> = Vec::new();
        for p in &pairs_found {
            let ref_key = &p.new_key;
            let Some((view, title, sheet_no)) = self.locate(ref_key).map(|(rf, ri)| {
                let (w, h) = rf.pages.get(ri).map_or((0.0, 0.0), |pg| (pg.width, pg.height));
                let (view, _) = rf.page_views.get(ri).copied().unwrap_or(([0.0, 0.0, w, h], 0.0));
                let info = rf.info(&self.store, ri);
                let sheet_no = if info.sheet_no.is_empty() { info.title.clone() } else { info.sheet_no.clone() };
                (view, info.title, sheet_no)
            }) else {
                continue;
            };
            let mm_per_pt = self.store.calibrations.get(ref_key).map_or(0.0, |c| c.mm_per_pt);
            let base = |old_key: Value| -> Value {
                json!({
                    "sheetNo": sheet_no, "title": title, "oldKey": old_key, "newKey": p.new_key,
                    "view": view, "mmPerPt": mm_per_pt,
                })
            };
            let Some(old_key) = &p.old_key else {
                let mut b = base(Value::Null);
                if let Some(o) = b.as_object_mut() {
                    o.insert("state".into(), Value::from("added"));
                }
                pairs.push(b);
                continue;
            };
            let d = diff_segments(&self.segs_of(old_key)?, &self.segs_of(ref_key)?, 1.5, None, 2.0);
            let mut b = base(Value::from(old_key.clone()));
            if let Some(o) = b.as_object_mut() {
                o.insert("d".into(), json!({ "removed": d.removed, "added": d.added }));
                o.insert("oldText".into(), Value::Array(self.words_of(old_key)));
                o.insert("newText".into(), Value::Array(self.words_of(ref_key)));
            }
            pairs.push(b);
        }
        let markups = self.markup_values();
        let res = describe_changes(&pairs, &markups, 6.0, 18.0, true);
        let text = changes_text(&res);
        let mut out = Map::new();
        out.insert("old".into(), Value::from(old_name));
        out.insert("new".into(), Value::from(new_name));
        if let Some(o) = res.as_object() {
            for (k, v) in o {
                out.insert(k.clone(), v.clone());
            }
        }
        out.insert("text".into(), Value::from(text.clone()));
        let out = Value::Object(out);
        self.cmp.changes = Some(out.clone());
        self.cmp.changes_text = text;
        Ok(out)
    }

    /// `runChanges`: run the list, keeping `changesBetween`'s error sentence in the changes box when it refuses.
    pub fn changes_run(&mut self) {
        if let Err(e) = self.changes_between() {
            self.cmp.changes = None;
            self.cmp.changes_text = e;
        }
    }

    /// `changes-csv`: the last list's rows as `What changed.csv` in the outbox (columns sheet, what, where, size,
    /// detail).
    pub fn changes_export_csv(&mut self) {
        let Some(res) = self.cmp.changes.clone() else { return };
        let cols = ["sheet", "what", "where", "size", "detail"];
        let mut rows: Vec<Vec<Cell>> = vec![cols.iter().map(|c| Cell::S((*c).to_string())).collect()];
        for r in changes_csv_rows(&res) {
            rows.push(
                cols.iter()
                    .map(|c| {
                        let s = match r.get(*c) {
                            Some(Value::String(x)) => x.clone(),
                            Some(Value::Null) | None => String::new(),
                            Some(x) => cc_markup::js::to_js_string(x),
                        };
                        Cell::S(s)
                    })
                    .collect(),
            );
        }
        let file = format!("{}.csv", t0("changes.file"));
        self.outbox.push((file, cc_markup::csv::to_csv(&rows).into_bytes()));
    }

    // ---- the Tasks tab's tool sections ----

    /// The Redline, Permit review comments, HAZOP node boxes and Site progress details of the Tasks tab
    /// (`tasks-ui.js`'s `details.mc-find` blocks), drawn below the task list.
    pub fn notes_tools_sections(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        let mut act: Option<ToolAct> = None;
        egui::CollapsingHeader::new(RichText::new(t0("redline.h")).strong().color(tok.text_strong)).id_salt("mc-redline").show(ui, |ui| {
            ui.label(RichText::new(t0("redline.note")).small().color(tok.text_dim));
            ui.horizontal(|ui| {
                ui.label(RichText::new(t0("redline.revision")).small().color(tok.text_dim));
                ui.add(crate::shell::field(&mut self.notestools.redline_rev).char_limit(60).desired_width(140.0));
            });
            ui.horizontal_wrapped(|ui| {
                if ui.add(crate::shell::Btn::new(t0("redline.export"))).clicked() {
                    act = Some(ToolAct::RedlineExport);
                }
                if ui.add(crate::shell::Btn::new(t0("redline.answers"))).clicked() {
                    act = Some(ToolAct::Pick("answers-open"));
                }
            });
            if !self.notestools.redline_status.is_empty() {
                ui.label(RichText::new(&self.notestools.redline_status).small().color(tok.text_dim));
            }
        });
        egui::CollapsingHeader::new(RichText::new(t0("permit.h")).strong().color(tok.text_strong)).id_salt("mc-permit").show(ui, |ui| {
            ui.label(RichText::new(t0("permit.note")).small().color(tok.text_dim));
            ui.horizontal_wrapped(|ui| {
                if ui.add(crate::shell::Btn::new(t0("permit.import"))).clicked() {
                    act = Some(ToolAct::Pick("permit-import"));
                }
            });
            if !self.notestools.permit_status.is_empty() {
                ui.label(RichText::new(&self.notestools.permit_status).small().color(tok.text_dim));
            }
        });
        egui::CollapsingHeader::new(RichText::new(t0("hazop.h")).strong().color(tok.text_strong)).id_salt("mc-hazop").show(ui, |ui| {
            ui.label(RichText::new(t0("hazop.note")).small().color(tok.text_dim));
            ui.horizontal(|ui| {
                ui.label(RichText::new(t0("hazop.scale")).small().color(tok.text_dim));
                ui.add(crate::shell::field(&mut self.notestools.hazop_scale).char_limit(8).desired_width(70.0));
            });
            ui.horizontal_wrapped(|ui| {
                if ui.add(crate::shell::Btn::new(t0("hazop.import"))).clicked() {
                    act = Some(ToolAct::Pick("hazop-import"));
                }
            });
            if !self.notestools.hazop_status.is_empty() {
                ui.label(RichText::new(&self.notestools.hazop_status).small().color(tok.text_dim));
            }
        });
        egui::CollapsingHeader::new(RichText::new(t0("progress.h")).strong().color(tok.text_strong)).id_salt("mc-progress").show(
            ui,
            |ui| {
                ui.label(RichText::new(t0("progress.note")).small().color(tok.text_dim));
                ui.horizontal_wrapped(|ui| {
                    if ui.add(crate::shell::Btn::new(t0("progress.import"))).clicked() {
                        act = Some(ToolAct::Pick("progress-import"));
                    }
                });
                if !self.notestools.progress_status.is_empty() {
                    ui.label(RichText::new(&self.notestools.progress_status).small().color(tok.text_dim));
                }
            },
        );
        match act {
            Some(ToolAct::RedlineExport) => {
                self.redline_export(false);
            }
            Some(ToolAct::Pick(what)) => self.want_pick = Some(what),
            None => {}
        }
    }

    // ---- the Notes tab ----

    /// The Notes tab (`tasks-ui.js`'s Notes pane, the tools part): voice notes and decisions, the decision form, the
    /// status line and the voice/decision list. The notes-ui `pnotes` block sits at the top of the tab
    /// (`markupnotes.rs` `notes_pnotes_panel`).
    pub fn notes_tools_panel(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        self.notes_pnotes_panel(ui, tok);
        ui.separator();
        let mut acts: Vec<NoteAct> = Vec::new();
        let all = self.markup_values();
        let rows = pinned(&all);
        let live = self.live_decisions();
        ui.vertical(|ui| {
            ui.label(RichText::new(t0("pnotes.pins.h")).strong().family(crate::theme::bold_family()).color(tok.text_strong));
            ui.label(RichText::new(t0("notes.note")).small().color(tok.text_dim));
            ui.horizontal_wrapped(|ui| {
                if ui.add(crate::shell::Btn::primary(t0("notes.record"))).clicked() {
                    acts.push(NoteAct::Pick("voice-pick"));
                }
                if ui.add(crate::shell::Btn::new(t0("notes.decide"))).clicked() {
                    acts.push(NoteAct::DecisionToggle);
                }
            });
            if self.notestools.decision_open {
                ui.label(RichText::new(t0("notes.decision.text")).small().color(tok.text_dim));
                ui.add(egui::TextEdit::multiline(&mut self.notestools.decision_text).desired_rows(3).char_limit(1000));
                ui.label(RichText::new(t0("notes.decision.replaces")).small().color(tok.text_dim));
                let shown = match live.iter().find(|(id, _)| *id == self.notestools.decision_supersedes) {
                    Some((_, text)) => text.clone(),
                    None => t0("notes.decision.none"),
                };
                egui::ComboBox::from_id_salt("mc-dec-sup").selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.notestools.decision_supersedes, String::new(), t0("notes.decision.none"));
                    for (id, text) in &live {
                        ui.selectable_value(&mut self.notestools.decision_supersedes, id.clone(), text);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.add(crate::shell::Btn::primary(t0("notes.decision.pin"))).clicked() {
                        acts.push(NoteAct::DecisionSave);
                    }
                    if ui.add(crate::shell::Btn::new(t0("dlg.cancel"))).clicked() {
                        acts.push(NoteAct::DecisionCancel);
                    }
                });
            }
            if !self.notestools.notes_status.is_empty() {
                ui.label(RichText::new(&self.notestools.notes_status).small().color(tok.text_dim));
            }
            ui.separator();
            if rows.is_empty() {
                ui.label(RichText::new(t0("notes.empty")).color(tok.text_dim));
            }
            for r in &rows {
                let id = r.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                let dec = r.get("decision").filter(|d| truthy(Some(d)));
                let voice = r.get("voice").filter(|v| truthy(Some(v)));
                let title = if let Some(d) = dec {
                    d.get("text").and_then(Value::as_str).unwrap_or("").to_string()
                } else {
                    let t = r.get("text").and_then(Value::as_str).unwrap_or("");
                    if t.is_empty() { t0("notes.voice.caption") } else { t.to_string() }
                };
                let sheet = self.sheet_title(r.get("sheet").and_then(Value::as_str).unwrap_or(""));
                let author = r.get("author").and_then(Value::as_str).unwrap_or("").to_string();
                let when = if let Some(d) = dec {
                    short_date(d.get("at").and_then(Value::as_str).unwrap_or(""))
                } else {
                    let s = voice.and_then(|v| v.get("dur")).and_then(Value::as_f64).unwrap_or(0.0);
                    t("notes.seconds", &[("s", Fill::N(s))])
                };
                let meta: Vec<String> = [sheet, author, when].into_iter().filter(|s| !s.is_empty()).collect();
                let chip = if let Some(d) = dec {
                    t0(&format!("notes.state.{}", skey(d.get("state").and_then(Value::as_str).unwrap_or("Decided"))))
                } else {
                    t0("notes.voice.subject")
                };
                if ui.selectable_label(false, RichText::new(&title).strong().family(crate::theme::bold_family())).clicked() {
                    acts.push(NoteAct::Jump(id.clone()));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(meta.join(", ")).small().color(tok.text_dim));
                    ui.label(RichText::new(&chip).small().color(tok.accent));
                });
                if voice.is_some() && ui.add(crate::shell::Btn::new(t0("notes.play"))).clicked() {
                    acts.push(NoteAct::Play(id.clone()));
                }
                ui.separator();
            }
        });
        for a in acts {
            match a {
                NoteAct::Jump(id) => {
                    let _ = self.jump_to(&id);
                }
                NoteAct::Play(id) => self.voice_play(&id),
                NoteAct::DecisionSave => {
                    let _ = self.decision_save();
                }
                NoteAct::DecisionToggle => {
                    let on = !self.notestools.decision_open;
                    self.notestools.decision_open = on;
                    if on {
                        self.notestools.decision_text.clear();
                        self.notestools.decision_supersedes.clear();
                    }
                }
                NoteAct::DecisionCancel => self.notestools.decision_open = false,
                NoteAct::Pick(what) => self.want_pick = Some(what),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_markup::i18n::t as tf;
    use cc_markup::model::Markup;
    use serde_json::json;

    fn blank(pages: u32, grid: &str) -> Vec<u8> {
        cc_io_markup::pages::blank_pdf(Some(&json!({ "paper": "letter", "grid": grid, "pages": pages })), "", 0.0)
    }

    fn fresh() -> PdfView {
        let mut v = PdfView::open("a.pdf", &blank(1, "none")).unwrap();
        v.set_zoom(1.0);
        v.clock = Some(1_791_806_400_000.0);
        v
    }

    fn notes(v: &PdfView) -> Vec<Markup> {
        v.store.all().into_iter().filter(|m| m.sheet() == "f1:0").cloned().collect()
    }

    /// A RIFF/WAVE file: 16-bit mono PCM at 8 kHz, `seconds` long.
    fn wav(seconds: f64) -> Vec<u8> {
        let byte_rate = 16_000u32;
        let data = (seconds * f64::from(byte_rate)) as usize;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&((36 + data) as u32).to_le_bytes());
        b.extend_from_slice(b"WAVE");
        b.extend_from_slice(b"fmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&8_000u32.to_le_bytes());
        b.extend_from_slice(&byte_rate.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data as u32).to_le_bytes());
        b.extend(std::iter::repeat_n(0u8, data));
        b
    }

    #[test]
    fn container_durations_are_read() {
        // WAV: data bytes over the byte rate
        assert!((wav_seconds(&wav(2.5)).unwrap() - 2.5).abs() < 1e-9);
        // Ogg/Opus: last granule less the pre-skip, at 48 kHz
        let mut ogg = Vec::new();
        ogg.extend_from_slice(b"OggS");
        ogg.extend_from_slice(&[0u8; 2]);
        ogg.extend_from_slice(&[0u8; 8]); // header page: granule 0
        ogg.extend_from_slice(b"OpusHead");
        ogg.extend_from_slice(&[1u8, 1u8]); // version, channels
        ogg.extend_from_slice(&312u16.to_le_bytes()); // pre-skip
        ogg.extend_from_slice(&48_000u32.to_le_bytes());
        ogg.extend_from_slice(b"OggS");
        ogg.extend_from_slice(&[0u8; 2]);
        ogg.extend_from_slice(&(48_000i64 * 3 + 312).to_le_bytes());
        assert!((ogg_seconds(&ogg).unwrap() - 3.0).abs() < 1e-9);
        // MP4: mvhd timescale 1000, duration 4500 → 4.5 s
        let mut mvhd = Vec::new();
        mvhd.extend_from_slice(&[0u8; 4]); // version 0 + flags
        mvhd.extend_from_slice(&[0u8; 8]); // creation + modification
        mvhd.extend_from_slice(&1000u32.to_be_bytes());
        mvhd.extend_from_slice(&4500u32.to_be_bytes());
        let box_ = |typ: &[u8], body: &[u8]| -> Vec<u8> {
            let mut o = Vec::new();
            o.extend_from_slice(&((8 + body.len()) as u32).to_be_bytes());
            o.extend_from_slice(typ);
            o.extend_from_slice(body);
            o
        };
        let moov = box_(b"moov", &box_(b"mvhd", &mvhd));
        assert!((mp4_seconds(&moov).unwrap() - 4.5).abs() < 1e-9);
        // WebM: Segment › Info (TimecodeScale 1 000 000, Duration 2500) → 2.5 s
        let mut info = Vec::new();
        info.extend_from_slice(&[0x2A, 0xD7, 0xB1, 0x83, 0x0F, 0x42, 0x40]); // TimecodeScale = 1_000_000
        info.extend_from_slice(&[0x44, 0x89, 0x88]);
        info.extend_from_slice(&2500f64.to_be_bytes());
        let mut seg = Vec::new();
        seg.extend_from_slice(&[0x15, 0x49, 0xA9, 0x66]);
        // the Info element id, then its size as a one-byte EBML size (0x80 | len)
        seg.push(0x80 | info.len() as u8);
        seg.extend_from_slice(&info);
        let mut seg_el = Vec::new();
        seg_el.extend_from_slice(&[0x18, 0x53, 0x80, 0x67]);
        seg_el.push(0x80 | seg.len() as u8);
        seg_el.extend_from_slice(&seg);
        assert!((webm_seconds(&seg_el).unwrap() - 2.5).abs() < 1e-9);
        // a file with no container hint falls back to the bit-rate estimate, and unknown extensions too
        assert!((audio_seconds("talk.bin", &[0u8; 6000]) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn permit_csv_becomes_open_notes_down_the_left_margin() {
        let mut v = fresh();
        v.tools.author = "Sam".into();
        let csv = "kind,where,rule,clause,required,found,source,comment,what to do\n\
                   fail,A-101,Exit width,1008,44 in,36 in,plan,The exit is narrow,Make it 44 in\n\
                   question,,Handrail height,,,39 in,plan,Which height applies?,Ask the designer\n\
                   nonsense,,,weird,,,plan,Not a comment,\n";
        v.import_permit_csv(csv);
        let ms = notes(&v);
        assert_eq!(ms.len(), 2);
        let first = &ms[0];
        assert_eq!(first.kind, "note");
        assert_eq!(first.subject, t0("permit.subject"));
        assert_eq!(first.status, "Open");
        assert_eq!(first.author, "Sam");
        assert!(first.text.starts_with(&format!("{}: Exit width. The exit is narrow", t0("permit.word.fail"))), "{}", first.text);
        assert!(first.text.contains(&format!("({}, {} 44 in, {} 36 in, A-101)", "1008", t0("permit.word.needs"), t0("permit.word.found"))));
        assert_eq!(first.comment, "Make it 44 in");
        assert_eq!(first.pts, Some(vec![[24.0, 768.0]]));
        let second = &ms[1];
        assert_eq!(second.pts, Some(vec![[24.0, 742.0]]));
        assert!(second.text.starts_with(&format!("{}: Handrail height. Which height applies?", t0("permit.word.question"))));
        let title = v.sheet_title("f1:0");
        let want = format!(
            "{} {}",
            tf("permit.done", &[("n", Fill::N(2.0)), ("sheet", Fill::S(title))]),
            tf("permit.bad", &[("n", Fill::N(1.0))])
        );
        assert_eq!(v.notestools.permit_status, want);
        assert_eq!(v.store.undo_stack.last().map(|s| s.label.clone()), Some(tf("permit.undo", &[("n", Fill::N(2.0))])));
        // a file with no rows says so; a file with no kind/comment columns skips every row
        v.import_permit_csv("kind,comment\n");
        assert_eq!(v.notestools.permit_status, t0("permit.none"));
        v.import_permit_csv("a,b\n1,2\n");
        assert_eq!(v.notestools.permit_status, t0("permit.none"));
    }

    #[test]
    fn progress_json_becomes_notes_newest_first_and_open_when_off_plan() {
        let mut v = fresh();
        v.tools.author = "Sam".into();
        let text = json!({
            "progress": [
                { "date": "2026-10-20", "label": "drone flight", "pct": 42, "remainingCut": 1200, "remainingFill": 0, "overCut": 0, "overFill": 0, "stockpile": 0, "dig": 0, "within": 0.9 },
                { "date": "2026-11-02", "label": "scan", "pct": 60, "remainingCut": 0, "remainingFill": 0, "overCut": 15, "overFill": 0, "stockpile": 0, "dig": 0, "within": 0 },
                { "date": "bad", "pct": 1 }
            ]
        })
        .to_string();
        v.import_progress_json(&text);
        let ms = notes(&v);
        assert_eq!(ms.len(), 2);
        // newest first: the Nov 2 scan (off plan → Open) then Oct 20 (within → Accepted)
        assert_eq!(ms[0].status, "Open");
        assert!(ms[0].text.starts_with("2026-11-02, scan: 60 % "), "{}", ms[0].text);
        assert!(ms[0].text.contains(&format!("15 m³ {}", t0("progress.w.overcut"))), "{}", ms[0].text);
        assert_eq!(ms[1].status, "Accepted");
        assert!(ms[1].text.starts_with("2026-10-20, drone flight: 42 % "), "{}", ms[1].text);
        assert!(ms[1].text.contains(&format!("{} 1,200 m³", t0("progress.w.cut"))));
        assert!(ms[1].text.contains(&format!("90 % {}", t0("progress.w.within"))));
        assert_eq!(ms[0].subject, t0("progress.subject"));
        assert_eq!(ms[0].pts, Some(vec![[24.0, 768.0]]));
        assert_eq!(ms[1].pts, Some(vec![[24.0, 742.0]]));
        let title = v.sheet_title("f1:0");
        let want = format!(
            "{} {}",
            tf("progress.done", &[("n", Fill::N(2.0)), ("sheet", Fill::S(title))]),
            tf("permit.bad", &[("n", Fill::N(1.0))])
        );
        assert_eq!(v.notestools.progress_status, want);
        assert_eq!(v.store.undo_stack.last().map(|s| s.label.clone()), Some(tf("progress.undo", &[("n", Fill::N(2.0))])));
        v.import_progress_json("[]");
        assert_eq!(v.notestools.progress_status, t0("progress.none"));
    }

    #[test]
    fn hazop_markers_are_rectangles_at_the_printed_scale() {
        let mut v = fresh();
        v.tools.author = "Sam".into();
        let mm = 72.0 / 25.4;
        let text = json!({
            "format": "cadcraft-hazop-markers", "version": 1, "sheet": "P-101", "unit": "mm",
            "nodes": [
                { "id": "1", "name": "Feed drum", "box": [100.0, 100.0, 150.0, 140.0], "equipment": ["V-101"], "lines": ["L-1"] },
                { "id": "2", "name": "Off the page", "box": [5000.0, 5000.0, 5100.0, 5100.0], "equipment": [], "lines": [] },
                { "name": "", "box": [1.0, 1.0, 2.0, 2.0] }
            ]
        })
        .to_string();
        v.import_hazop_json(&text);
        let ms = notes(&v);
        assert_eq!(ms.len(), 1);
        let m = &ms[0];
        assert_eq!(m.kind, "rect");
        assert_eq!(m.status, "Open");
        assert_eq!(m.subject, t0("hazop.subject"));
        assert_eq!(m.author, "Sam");
        let r = m.rect.expect("a rect");
        assert!((r[0] - 100.0 * mm).abs() < 1e-6 && (r[1] - 100.0 * mm).abs() < 1e-6, "{r:?}");
        assert!((r[2] - 150.0 * mm).abs() < 1e-6 && (r[3] - 140.0 * mm).abs() < 1e-6, "{r:?}");
        assert_eq!(m.text, format!("{} 1: Feed drum. {} V-101. {} L-1", t0("hazop.w.node"), t0("hazop.w.equipment"), t0("hazop.w.lines")));
        let title = v.sheet_title("f1:0");
        let want = format!(
            "{} {} {}",
            tf("hazop.done", &[("n", Fill::N(1.0)), ("sheet", Fill::S(title))]),
            tf("hazop.outside", &[("n", Fill::N(1.0))]),
            tf("permit.bad", &[("n", Fill::N(1.0))])
        );
        assert_eq!(v.notestools.hazop_status, want);
        assert_eq!(v.store.undo_stack.last().map(|s| s.label.clone()), Some(tf("hazop.undo", &[("n", Fill::N(1.0))])));
        // a comma decimal and a half-size print
        let mut v2 = fresh();
        v2.notestools.hazop_scale = "0,5".into();
        let one = json!({
            "format": "cadcraft-hazop-markers", "version": 1,
            "nodes": [{ "id": "7", "name": "Pump", "box": [100.0, 100.0, 200.0, 200.0] }]
        })
        .to_string();
        v2.import_hazop_json(&one);
        let m2 = &notes(&v2)[0];
        let r2 = m2.rect.expect("a rect");
        assert!((r2[0] - 50.0 * mm).abs() < 1e-6 && (r2[2] - 100.0 * mm).abs() < 1e-6, "{r2:?}");
        // a scale that is not above zero; no nodes in the file
        v2.notestools.hazop_scale = "0".into();
        v2.import_hazop_json(&one);
        assert_eq!(v2.notestools.hazop_status, t0("hazop.badscale"));
        v2.notestools.hazop_scale = "1".into();
        v2.import_hazop_json("{}");
        assert_eq!(v2.notestools.hazop_status, t0("hazop.none"));
    }

    #[test]
    fn redline_answers_set_status_and_thread_and_bad_files_say_why() {
        let mut v = fresh();
        // a markup to answer
        let key = v.sheet_key();
        v.tools.set_tool(&mut v.store, &key, "rect");
        let a = [100.0, 100.0];
        let b = [200.0, 160.0];
        v.gesture_down(a, v.screen_of(a), false, false);
        v.tools.mv(&v.store, b, v.screen_of(b), false);
        v.gesture_up(b, v.screen_of(b), false);
        let id = v.tools.sel[0].clone();
        v.tools.sel.clear();
        let answers = json!({
            "format": "cc-redline-answers", "v": 1, "items": [
                { "id": id, "decision": "accepted", "note": "Drawn in rev B." },
                { "id": "nope", "decision": "done" }
            ]
        })
        .to_string();
        v.redline_answers(&answers);
        assert_eq!(v.notestools.redline_status, tf("redline.applied", &[("n", Fill::N(1.0)), ("unknown", Fill::N(1.0))]));
        let m = v.store.get(&id).unwrap();
        assert_eq!(m.status, "Accepted");
        assert!(m.replies.iter().any(|r| r.text == "Drawn in rev B." && r.author == "CadCraft"), "{:?}", m.replies);
        let st = v.store.undo_stack.last().map(|s| s.label.clone());
        assert_eq!(st.as_deref(), Some("Redline answers"));
        // not JSON, and JSON of the wrong format
        v.redline_answers("{");
        assert!(v.notestools.redline_status.starts_with("That is not a redline answers file: "), "{}", v.notestools.redline_status);
        v.redline_answers(r#"{"format":"other"}"#);
        assert!(
            v.notestools.redline_status.contains("That is not a redline answers file (format cc-redline-answers)"),
            "{}",
            v.notestools.redline_status
        );
    }

    #[test]
    fn redline_export_writes_the_package_with_the_revision_in_its_name() {
        let mut v = fresh();
        let key = v.sheet_key();
        v.tools.set_tool(&mut v.store, &key, "rect");
        let a = [100.0, 100.0];
        let b = [200.0, 160.0];
        v.gesture_down(a, v.screen_of(a), false, false);
        v.tools.mv(&v.store, b, v.screen_of(b), false);
        v.gesture_up(b, v.screen_of(b), false);
        v.tools.sel.clear();
        v.notestools.redline_rev = "B".into();
        v.tools.author = "Sam".into();
        let n = v.redline_export(false);
        assert_eq!(n, 1);
        assert_eq!(v.outbox.len(), 1);
        assert_eq!(v.outbox[0].0, "a-B.redline.json");
        let text = String::from_utf8(v.outbox[0].1.clone()).unwrap();
        assert!(text.starts_with("{\n \"format\": \"cc-redline\""), "{}", &text[..text.len().min(80)]);
        let pkg: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(pkg["format"], json!("cc-redline"));
        assert_eq!(pkg["revision"], json!("B"));
        assert_eq!(pkg["by"], json!("Sam"));
        assert_eq!(pkg["items"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(pkg["items"][0]["kind"], json!("area"));
        assert_eq!(v.notestools.redline_status, tf("redline.exported", &[("n", Fill::N(1.0))]));
        assert_eq!(v.tools.message, tf("redline.exported", &[("n", Fill::N(1.0))]));
        // every markup answered and Accepted: nothing open to send
        let mut v2 = fresh();
        v2.notestools.redline_rev.clear();
        assert_eq!(v2.redline_export(false), 0);
        assert!(v2.outbox.is_empty());
        assert_eq!(v2.notestools.redline_status, t0("redline.none"));
    }

    #[test]
    fn voice_add_makes_a_voice_note_and_play_hands_the_bytes_to_save() {
        let mut v = fresh();
        v.tools.author = "Sam".into();
        let w = wav(2.5);
        v.voice_add("talk.wav", &w).unwrap();
        let ms = notes(&v);
        assert_eq!(ms.len(), 1);
        let m = &ms[0];
        assert_eq!(m.kind, "note");
        assert_eq!(m.text, t0("notes.voice.caption"));
        assert_eq!(m.subject, t0("notes.voice.subject"));
        assert_eq!(m.author, "Sam");
        assert_eq!(m.pts, Some(vec![[306.0, 396.0]]));
        let voice = m.extra.get("voice").cloned().unwrap();
        assert_eq!(voice["mime"], json!("audio/wav"));
        assert_eq!(voice["dur"], json!(2.5));
        assert_eq!(voice["by"], json!("Sam"));
        assert_eq!(voice["data"], json!(cc_markup::imagestamp::b64_encode(&w)));
        assert_eq!(v.notestools.notes_status, tf("notes.saved", &[("s", Fill::N(2.5))]));
        assert_eq!(v.store.undo_stack.last().map(|s| s.label.clone()), Some(t0("notes.undo.voice")));
        // Play: no audio device in the shell → the bytes go to the host's save, status notes.noplay
        v.voice_play(&m.id);
        assert_eq!(v.outbox.len(), 1);
        assert_eq!(v.outbox[0].0, format!("{}.wav", m.id));
        assert_eq!(v.outbox[0].1, w);
        assert_eq!(v.notestools.notes_status, t0("notes.noplay"));
        // a recording over two minutes is refused with the engine's sentence, nothing added
        let mut v2 = fresh();
        let long = wav(121.0);
        let e = v2.voice_add("long.wav", &long).unwrap_err();
        assert_eq!(e, v2.notestools.notes_status);
        assert!(e.contains("too long"), "{e}");
        assert!(v2.store.markups.is_empty());
    }

    #[test]
    fn decisions_pin_supersede_and_refuse_empty_words() {
        let mut v = fresh();
        v.tools.author = "Sam".into();
        // the form: empty words are refused, the form stays open
        v.notestools.decision_open = true;
        v.notestools.decision_text = "   ".into();
        let e = v.decision_save().unwrap_err();
        assert_eq!(e, "A decision needs its words.");
        assert_eq!(v.notestools.notes_status, e);
        assert!(v.notestools.decision_open);
        assert!(v.store.markups.is_empty());
        // a decision pins at the middle of the open sheet
        v.notestools.decision_text = "Hold the wall at 44 in.".into();
        v.decision_save().unwrap();
        assert_eq!(v.notestools.notes_status, t0("notes.pinned"));
        assert!(!v.notestools.decision_open);
        let ms = notes(&v);
        assert_eq!(ms.len(), 1);
        let first = &ms[0];
        assert_eq!(first.kind, "note");
        assert_eq!(first.subject, "Decision");
        assert_eq!(first.text, "Hold the wall at 44 in.");
        assert_eq!(first.pts, Some(vec![[306.0, 396.0]]));
        assert_eq!(first.author, "Sam");
        let d = first.extra.get("decision").cloned().unwrap();
        assert_eq!(d["text"], json!("Hold the wall at 44 in."));
        assert_eq!(d["state"], json!("Decided"));
        // the live decisions list offers it, cut to 60 characters
        let live = v.live_decisions();
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].0, first.id);
        assert_eq!(live[0].1, "Hold the wall at 44 in.");
        // a second decision replaces it: the first becomes Superseded
        v.notestools.decision_open = true;
        v.notestools.decision_text = "Hold the wall at 46 in instead.".into();
        v.notestools.decision_supersedes = first.id.clone();
        v.decision_save().unwrap();
        assert_eq!(v.store.markups.len(), 2);
        let old = v.store.get(&first.id).unwrap();
        let od = old.extra.get("decision").cloned().unwrap();
        assert_eq!(od["state"], json!("Superseded"));
        let second = notes(&v).into_iter().find(|m| m.id != first.id).unwrap();
        let nd = second.extra.get("decision").cloned().unwrap();
        assert_eq!(nd["state"], json!("Decided"));
        // the list now has one live (Decided) decision
        assert_eq!(v.live_decisions().len(), 1);
        // an id that is not a decision is refused
        v.notestools.decision_text = "Wrong.".into();
        v.notestools.decision_supersedes = "nope".into();
        let e = v.decision_save().unwrap_err();
        assert!(e.contains("There is no decision"), "{e}");
        assert_eq!(v.notestools.notes_status, e);
    }

    #[test]
    fn changes_between_lists_the_changed_lines_and_exports_csv() {
        // one file: the refusal (the JS error text is kept as typed)
        let mut v = fresh();
        let e = v.changes_between().unwrap_err();
        assert_eq!(e, "Open two plan sets (two PDF files) to compare them.");
        v.changes_run();
        assert!(v.cmp.changes.is_none());
        assert_eq!(v.cmp.changes_text, e);
        // a second file with the same one page (no sheet numbers → paired by page order) and a square grid:
        // the lines differ, so the sheet changed
        v.add_file("b.pdf", &blank(1, "square")).unwrap();
        v.changes_run();
        let res = v.cmp.changes.clone().expect("the change list");
        assert_eq!(res["old"], json!("a.pdf"));
        assert_eq!(res["new"], json!("b.pdf"));
        assert_eq!(res["totals"]["sheets"], json!(1));
        assert_eq!(res["totals"]["changed"], json!(1));
        assert_eq!(res["sheets"][0]["status"], json!("changed"));
        assert!(res["sheets"][0]["summary"].as_str().unwrap().contains("area"), "{}", res["sheets"][0]["summary"]);
        let text = res["text"].as_str().unwrap();
        assert!(text.contains("1 of 1 matched sheets changed"), "{text}");
        assert_eq!(v.cmp.changes_text, text);
        assert!(!v.cmp.changes_text.is_empty());
        // CSV: header + at least one drawing-area row
        v.changes_export_csv();
        assert_eq!(v.outbox.len(), 1);
        assert_eq!(v.outbox[0].0, "What changed.csv");
        let csv = String::from_utf8(v.outbox[0].1.clone()).unwrap();
        assert!(csv.starts_with('\u{feff}'));
        let lines: Vec<&str> = csv.trim_start_matches('\u{feff}').lines().collect();
        assert_eq!(lines[0], "sheet,what,where,size,detail");
        assert!(lines.len() >= 2, "{csv}");
        assert!(lines[1].contains("drawing added"), "{}", lines[1]);
    }
}
