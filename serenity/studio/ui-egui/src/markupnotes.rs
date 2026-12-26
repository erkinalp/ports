//! MarkupCraft's notes, the pasteboard and private notes in egui (`notes-ui.js` of 0.16.0; 0.9 NOTES.1): the
//! section at the top of the Notes tab, the passphrase dialogs, the Properties control ("This markup is") and the
//! small Note / Private tags on the sheet. The sealing is `cc_markup::private_notes` and the packing/adoption
//! `cc_markup::notes`; the store's `notesShown` / `defaultScope` / `isShared` / `shown` live on `cc_markup::model::Store`.
//!
//!   - A note (`scope: "note"`) shows and hides with one switch, never prints, and is left out of `all`/`onSheet`
//!     (lists, exports, copies), so what leaves the app leaves it out; `notes::clean_copy` is Save a clean copy's engine.
//!   - A private note (`scope: "private"`) is the same, sealed with the writer's passphrase; `lock` seals the private
//!     notes back into their file's sealed list (or the host store) and takes them out of memory and the undo history.
//!   - The pasteboard is the desk around the sheet: a markup wholly on it (`offPage`) counts as a note whatever it is.
//!     "Show the pasteboard" boxes the sheet and every non-shared markup beside it and zooms to that; a Copy area
//!     snapshot is placed beside the sheet (the `onToBoard` hand-off of `areacopy-ui.js`).
//!   - The pnotes block's "Save a clean copy" button (`pnotes.clean`, 0.16.0 `notes-ui.js` `btn('clean', …)`) runs
//!     `save-ui.js` `saveClean` through [`PdfView::save_clean`] (markupslip.rs, MRK-015): a copy to send with no
//!     notes, private notes or pasteboard items.
//!
//! Commands (`markup.notes`): `open` / `close` / `toggle` (the Notes tab), `shown:on|off`, `board`, `scope:regular|
//! note|private` (the selection), `new:regular|note|private` (what new markups are) and the port's direct
//! `seal` / `adopt` / `file` actions over the keychain and the in-memory host store.
//!
//! Spec gaps: the desktop port has no IndexedDB host binding, so the host store is this window's in-memory map of
//! sealed blobs under a uid (`notes_host`, as the Notes panel of FP14.markupcraft.193 had it), and the "Sending this
//! file" words are always `pnotes.send.note` (no project host store is announced); the file read/write of notes
//! (`/MarkupCraftNotes`) is not wired into the PDF writer/reader yet, so a save keeps neither plain nor sealed notes
//! and `packFor`/`stateFor`/`restore` are not called by Save or recovery here; the pnotes block's Save a clean copy
//! button (`pnotes.clean`) is MRK-015's `save_clean` (save-ui.js `saveClean`); a sealed blob is adopted onto the
//! current file's pages (sealed markups carry a page index), which is exact for one file and approximate when
//! several files' blobs are mixed.

use cc_markup::i18n::{Fill, t, t0};
use cc_markup::model::Markup;
use cc_markup::notes::NotesHost;
use cc_markup::private_notes::{KeyStore, Keychain, MIN_PASS, Random};
use egui::RichText;
use serde_json::{Map, Value, json};

use crate::pdfview::PdfView;
use crate::theme::Tokens;

/// `markup.notes`' one-line description of its actions (the command's params doc mirrors this).
pub const NOTES_ACTIONS: &str =
    "open | close | toggle | shown:on|off | board | scope:regular|note|private | new:regular|note|private | seal | adopt | file";

struct UiKeyStore {
    rec: Option<Value>,
}
impl KeyStore for UiKeyStore {
    fn get(&mut self) -> Option<Value> {
        self.rec.clone()
    }
    fn set(&mut self, v: &Value) {
        self.rec = Some(v.clone());
    }
    fn clear(&mut self) {
        self.rec = None;
    }
}

struct UiHost<'a>(&'a mut std::collections::BTreeMap<String, Vec<Value>>);
impl NotesHost for UiHost<'_> {
    fn read(&mut self, uid: &str) -> Vec<Value> {
        self.0.get(uid).cloned().unwrap_or_default()
    }
    fn write(&mut self, uid: &str, blobs: &[Value]) {
        self.0.insert(uid.to_string(), blobs.to_vec());
    }
}

/// The browser's `crypto.getRandomValues` stand-in: a deterministic xorshift the seed advances per operation (a
/// fixed clock makes tests repeatable, as `markup.clock` does for ids).
struct UiRng(u64);
impl Random for UiRng {
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            out.push((self.0 & 0xff) as u8);
        }
        out
    }
}

/// The passphrase / forget dialog `ensureOpen`/`openMore`/`forget` open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptMode {
    Setup,
    Unlock,
    More,
    Forget,
}

/// What the dialog does once the keychain is open (the action that called `ensureOpen`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptThen {
    None,
    NewPrivate,
    ScopePrivate(Vec<String>),
}

/// The open prompt (`notes_prompt` on `MarkupTools`, drawn by [`PdfView::notes_dialog`]).
#[derive(Debug, Clone)]
pub struct NotesPrompt {
    pub mode: PromptMode,
    pub pass: String,
    pub again: String,
    pub remember: bool,
    /// the refusal shown under the fields (`pnotes.pass.short`, `pnotes.pass.differ`, `pnotes.pass.wrong`)
    pub error: String,
    pub then: PromptThen,
}

impl NotesPrompt {
    fn new(mode: PromptMode, then: PromptThen) -> NotesPrompt {
        NotesPrompt { mode, pass: String::new(), again: String::new(), remember: true, error: String::new(), then }
    }
}

/// One tag `paintTags` draws: its screen position (before the view's origin and the text's width), its words and
/// whether it is a private note.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteTag {
    pub x: f32,
    pub y: f32,
    pub private: bool,
    pub text: String,
}

/// One action the `pnotes` block raised.
enum PnotesAct {
    Toggle(bool),
    NewScope(&'static str),
    Board,
    Snapshot,
    Unlock,
    Lock,
    More,
    Forget,
    Clean,
    Jump(String),
}

/// The catalog's words for a scope value (`''` regular, `note`, `private`).
fn scope_label(v: &str) -> String {
    t0(match v {
        "note" => "pnotes.scope.note",
        "private" => "pnotes.scope.private",
        _ => "pnotes.scope.regular",
    })
}

/// UTF-16 length, as the JS `.length` the passphrase check uses.
fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

impl PdfView {
    fn notes_rng(&self) -> UiRng {
        let seed = (self.store.env.now_ms as u64)
            ^ self.store.env.count.wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ self.store.version.wrapping_mul(0x2545_f491_4f6c_dd1d)
            ^ self.tools.notes_host_seq.wrapping_mul(0x0000_0001_0000_01b3);
        UiRng(if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed })
    }

    /// The keychain's state from the stored record (`off` | `locked` | `open`).
    pub fn notes_keychain_state(&self) -> &'static str {
        let mut store = UiKeyStore { rec: self.tools.notes_key.clone() };
        let mut rng = self.notes_rng();
        let mut kc = Keychain::new(&mut store, &mut rng);
        kc.load()
    }

    /// `allBlobs()`: every sealed blob this window holds (the file's sealed list, the last sealed one, the host store).
    fn notes_all_blobs(&self) -> Vec<Value> {
        let mut v = self.tools.notes_sealed.clone();
        if let Some(b) = &self.tools.notes_blob {
            v.push(b.clone());
        }
        if let Some(uid) = &self.tools.notes_uid
            && let Some(list) = self.tools.notes_host.get(uid)
        {
            v.extend(list.clone());
        }
        v
    }

    /// `markup.notes`: the actions in [`NOTES_ACTIONS`].
    pub fn notes_act(&mut self, name: &str) -> Result<(), String> {
        match name {
            "open" => self.tab = "notes",
            "close" => {
                if self.tab == "notes" {
                    self.tab = "props";
                }
            }
            "toggle" => {
                self.tab = if self.tab == "notes" { "props" } else { "notes" };
            }
            "shown:on" => self.notes_toggle(Some(true)),
            "shown:off" => self.notes_toggle(Some(false)),
            "board" => self.notes_show_board(),
            "seal" => self.notes_seal_private(),
            "adopt" => self.notes_adopt_from_uid(),
            "file" => self.notes_file_private(),
            other if other.starts_with("scope:") => {
                let ids = self.tools.sel.clone();
                self.notes_set_scope(&ids, &other["scope:".len()..]);
            }
            other if other.starts_with("new:") => {
                self.notes_set_default_scope(&other["new:".len()..]);
            }
            other => return Err(format!("markup.notes: unknown action {other} ({NOTES_ACTIONS})")),
        }
        Ok(())
    }

    /// `toggle(on)`: the Show notes switch; notes hide, the selection clears, nothing else changes (a view state).
    pub fn notes_toggle(&mut self, on: Option<bool>) {
        let on = on.unwrap_or(!self.store.notes_shown);
        self.store.notes_shown = on;
        self.tools.prefs_dirty = true;
        if !on {
            self.tools.sel.clear();
        }
        self.tools.message = t0(if on { "pnotes.shown" } else { "pnotes.hidden" });
    }

    /// `localStorage['markupcraft.notesShown'] != '0'`: the kept prefs' value for the Show notes switch.
    pub fn notes_load_prefs(&mut self, prefs: &Value) {
        self.store.notes_shown = match prefs.get("notesShown") {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => cc_markup::notes::notes_shown(Some(s)),
            _ => true,
        };
    }

    /// To keep the Show notes switch between runs (`prefs_json`).
    pub fn notes_prefs(&self) -> Value {
        cc_markup::notes::notes_shown_setting(self.store.notes_shown).map_or(Value::Bool(true), |v| Value::String(v.to_string()))
    }

    /// Open the passphrase prompt for the current keychain state (setup when never set up, unlock when locked).
    fn open_notes_prompt(&mut self, then: PromptThen) {
        let mode = if self.notes_keychain_state() == "off" { PromptMode::Setup } else { PromptMode::Unlock };
        self.tools.notes_prompt = Some(NotesPrompt::new(mode, then));
    }

    /// `setScope(list, scope)`: what the selected markups are. Private asks for the passphrase first; the change is
    /// one undo step (`pnotes.undo`), and showing a note turns notes on.
    pub fn notes_set_scope(&mut self, ids: &[String], scope: &str) -> bool {
        let scope = match scope {
            "note" => "note",
            "private" => "private",
            _ => "",
        };
        let valid: Vec<String> =
            ids.iter().filter(|id| self.store.get(id).is_some_and(|m| !m.locked && m.kind != "foreign")).cloned().collect();
        if valid.is_empty() {
            return false;
        }
        if scope == "private" && self.notes_keychain_state() != "open" {
            self.open_notes_prompt(PromptThen::ScopePrivate(valid));
            return false;
        }
        let label = t0("pnotes.undo");
        let value = if scope.is_empty() { Value::Null } else { Value::String(scope.to_string()) };
        let mut patch = Map::new();
        patch.insert("scope".into(), value);
        if self
            .store
            .change(&label, |tx| {
                for id in &valid {
                    tx.update(id, &patch, true);
                }
                Ok(())
            })
            .is_err()
        {
            return false;
        }
        if !scope.is_empty() && !self.store.notes_shown {
            self.notes_toggle(Some(true));
        }
        true
    }

    /// The "New markups are" choice (`store.defaultScope`): every markup added from now takes it as its scope.
    pub fn notes_set_default_scope(&mut self, v: &str) -> bool {
        let v = match v {
            "note" => "note",
            "private" => "private",
            _ => "",
        };
        if v == "private" && self.notes_keychain_state() != "open" {
            self.open_notes_prompt(PromptThen::NewPrivate);
            return false;
        }
        self.store.default_scope = if v.is_empty() { None } else { Some(v.to_string()) };
        if !v.is_empty() && !self.store.notes_shown {
            self.notes_toggle(Some(true));
        }
        self.tools.message = t0(&format!("pnotes.new.{}", if v.is_empty() { "regular" } else { v }));
        true
    }

    /// `boardBox()`: the sheet's view box grown 40 % across and 8 % up and down, then by every non-shared markup on
    /// the sheet (the pasteboard's extent).
    pub fn notes_board_box(&self) -> Option<[f64; 4]> {
        let key = self.cur.page_keys.get(self.page)?;
        let (v, _) = self.cur.page_views.get(self.page).copied()?;
        let mx = (v[2] - v[0]) * 0.4;
        let my = (v[3] - v[1]) * 0.08;
        let mut b = [v[0] - mx, v[1] - my, v[2] + mx, v[3] + my];
        for m in self.store.every_on(key) {
            if self.is_shared_markup(m) {
                continue;
            }
            if let Some(x) = m.rough_box() {
                b[0] = b[0].min(x[0]);
                b[1] = b[1].min(x[1]);
                b[2] = b[2].max(x[2]);
                b[3] = b[3].max(x[3]);
            }
        }
        Some(b)
    }

    /// `showBoard()`: show the notes if hidden and zoom to [`Self::notes_board_box`] at 95 % of the view.
    pub fn notes_show_board(&mut self) {
        let Some(b) = self.notes_board_box() else {
            self.tools.message = t0("need.pdf");
            return;
        };
        if !self.store.notes_shown {
            self.notes_toggle(Some(true));
        }
        self.zoom_to_box(b, 0.95);
    }

    /// `placeSnapshot(clip)`: a Copy area clip as an image markup beside the sheet at its size on paper, under
    /// what is already there, with the default scope (a note unless "New markups are private notes"), then the same
    /// "show the pasteboard" as the JS.
    pub fn notes_place_snapshot(&mut self, clip: &Value) -> Option<Markup> {
        if clip.is_null() {
            return None;
        }
        let key = self.cur.page_keys.get(self.page).cloned()?;
        let (v, _) = self.cur.page_views.get(self.page).copied()?;
        let gap = 18.0;
        let px = clip.get("px").and_then(Value::as_array)?;
        let scale = clip.get("ptPerPx").and_then(Value::as_f64).unwrap_or(0.0);
        let w = px.first().and_then(Value::as_f64).unwrap_or(0.0) * scale;
        let h = px.get(1).and_then(Value::as_f64).unwrap_or(0.0) * scale;
        let mut top = v[3];
        for m in self.store.every_on(&key) {
            if let Some(b) = m.rough_box()
                && b[0] > v[2]
            {
                top = top.min(b[1] - gap);
            }
        }
        let rect = [v[2] + gap, top - h, v[2] + gap + w, top];
        let mut f = Map::new();
        f.insert("sheet".into(), Value::String(key));
        f.insert("type".into(), Value::String("image".into()));
        f.insert("rect".into(), json!(rect));
        f.insert("img".into(), Value::String(clip.get("src").and_then(Value::as_str).unwrap_or("").to_string()));
        f.insert("author".into(), Value::String(self.tools.author.clone()));
        f.insert(
            "scope".into(),
            Value::String(if self.store.default_scope.as_deref() == Some("private") { "private" } else { "note" }.to_string()),
        );
        self.tick();
        let label = t0("pnotes.undo.snapshot");
        let made = self.store.change(&label, |tx| tx.add_fields(&f)).ok();
        self.notes_show_board();
        self.tools.message = t0("pnotes.snapshot.done");
        made
    }

    /// `paintTags`: the Note / Private tags at the top left of each note on the sheet (screen pixels from the page's
    /// top left), when notes are shown; shared markups and foreign annotations get none.
    pub fn note_tag_items(&self) -> Vec<NoteTag> {
        if !self.store.notes_shown {
            return Vec::new();
        }
        let Some(key) = self.cur.page_keys.get(self.page) else { return Vec::new() };
        let Some(info) = self.cur.pages.get(self.page) else { return Vec::new() };
        let z = self.zoom;
        let mut out = Vec::new();
        for m in self.store.every_on(key) {
            if self.is_shared_markup(m) || m.kind == "foreign" || !self.store.shown(m) {
                continue;
            }
            let Some(b) = m.rough_box() else { continue };
            let (vx, vy) = cc_io_takeoff::pdfread::to_viewport(&info.transform, b[0], b[3]);
            let private = m.is_private();
            out.push(NoteTag {
                x: (vx * z) as f32,
                y: (vy * z) as f32,
                private,
                text: t0(if private { "pnotes.tag.private" } else { "pnotes.tag.note" }),
            });
        }
        out
    }

    /// Draw the tags in `paintTags`' style: a 14 px bar 15 px above the markup's top left (10 px semibold white
    /// text, 8 px padding; `#6d3fc4` for a private note, `#9a6a00` for a note).
    pub fn paint_note_tags(&self, painter: &egui::Painter, origin: egui::Pos2) {
        let font = egui::FontId::new(10.0, crate::theme::bold_family());
        let white = egui::Color32::WHITE;
        for tag in self.note_tag_items() {
            let x = origin.x + tag.x;
            let y = origin.y + tag.y;
            let galley = painter.layout_no_wrap(tag.text.clone(), font.clone(), white);
            let w = galley.size().x + 8.0;
            let bg = if tag.private { egui::Color32::from_rgb(0x6d, 0x3f, 0xc4) } else { egui::Color32::from_rgb(0x9a, 0x6a, 0x00) };
            painter.rect_filled(egui::Rect::from_min_size(egui::pos2(x, y - 15.0), egui::vec2(w, 14.0)), 0.0, bg);
            painter.text(egui::pos2(x + 4.0, y - 4.5), egui::Align2::LEFT_BOTTOM, tag.text, font.clone(), white);
        }
    }

    /// The sheet title for a sheet key (the notes list's right-hand words).
    pub fn notes_sheet_title(&self, key: &str) -> String {
        self.files()
            .into_iter()
            .find_map(|f| f.page_keys.iter().position(|k| k == key).map(|i| f.title(&self.store, i)))
            .unwrap_or_default()
    }

    /// `setScope`'s control in Properties: a combo of Regular markup / A note / A private note, selected when every
    /// markup in `list` agrees ("" = mixed), calling [`Self::notes_set_scope`] with the list's ids on a pick.
    pub fn notes_scope_control(&mut self, ui: &mut egui::Ui, list: &[&Markup]) {
        let vals: std::collections::BTreeSet<&'static str> = list.iter().map(|m| cc_markup::notes::scope_value(m)).collect();
        let cur = if vals.len() == 1 { vals.iter().next().copied().unwrap_or("") } else { "" };
        let ids: Vec<String> = list.iter().map(|m| m.id.clone()).collect();
        let l = ui.label(RichText::new(t0("pnotes.scope.label")).small());
        let mut pick: Option<&'static str> = None;
        egui::ComboBox::from_id_salt("mc-pn-scope")
            .selected_text(scope_label(cur))
            .show_ui(ui, |ui| {
                for v in ["", "note", "private"] {
                    if ui.selectable_label(cur == v, scope_label(v)).clicked() && cur != v {
                        pick = Some(v);
                    }
                }
            })
            .response
            .labelled_by(l.id);
        if let Some(v) = pick {
            self.notes_set_scope(&ids, v);
        }
    }

    /// `adopt(f)` for the open file's pages: open what this keychain can of the file's sealed list and the host
    /// store, put the markups on their sheets (no undo step) and keep the blobs that did not open.
    fn notes_adopt_with(&mut self, kc: &Keychain<'_>) -> usize {
        let sealed = self.tools.notes_sealed.clone();
        let uid = self.tools.notes_uid.clone();
        let host_blobs = uid.as_ref().and_then(|u| self.tools.notes_host.get(u)).cloned().unwrap_or_default();
        let page_keys = self.cur.page_keys.clone();
        let (add, left_sealed, left_host) = cc_markup::notes::adopt_lists_on_pages(kc, &sealed, &host_blobs, &page_keys);
        self.tools.notes_sealed = left_sealed;
        if let Some(u) = uid
            && !host_blobs.is_empty()
        {
            self.tools.notes_host.insert(u, left_host);
        }
        let add: Vec<Markup> = add.into_iter().filter(|m| !self.store.markups.contains_key(&m.id)).collect();
        let n = add.len();
        if n > 0 {
            self.store.load(add, Vec::new(), Vec::new(), None, None);
        }
        n
    }

    /// `adoptAll()`: every blob this window holds.
    fn notes_adopt_all(&mut self, kc: &Keychain<'_>) -> usize {
        self.notes_adopt_with(kc)
    }

    /// `lock()`: seal this person's private notes back into their file's sealed list (the host store when a uid is
    /// set), take them out of memory and the undo history, drop the default scope and lock the keychain.
    pub fn notes_lock(&mut self) {
        let all: Vec<Markup> = self.store.markups.values().cloned().collect();
        let keys = self.cur.page_keys.clone();
        let page_index = |sheet: &str| keys.iter().position(|k| k == sheet);
        let (rec, blob) = {
            let mut store = UiKeyStore { rec: self.tools.notes_key.clone() };
            let mut rng = self.notes_rng();
            let mut kc = Keychain::new(&mut store, &mut rng);
            let st = kc.load();
            let blob = if st == "open" {
                cc_markup::notes::seal_private_on_pages(&all, &self.tools.author, &mut kc, &page_index).ok().flatten()
            } else {
                None
            };
            kc.lock();
            (store.rec, blob)
        };
        self.tools.notes_key = rec;
        if let Some(b) = blob {
            if let Some(uid) = self.tools.notes_uid.clone() {
                let mut list = self.tools.notes_host.get(&uid).cloned().unwrap_or_default();
                list.push(b);
                self.tools.notes_host.insert(uid, list);
            } else {
                self.tools.notes_sealed.push(b);
            }
        }
        self.store.markups.retain(|_, m| !m.is_private());
        self.store.undo_stack.clear();
        self.store.redo_stack.clear();
        if self.store.default_scope.as_deref() == Some("private") {
            self.store.default_scope = None;
        }
        self.tools.sel.clear();
        self.store.version = self.store.version.saturating_add(1);
        self.tools.message = t0("pnotes.locked");
    }

    /// `forget()`'s action after its question: lock first when open, then forget the keys on this device.
    fn notes_forget_keys(&mut self) {
        if self.notes_keychain_state() == "open" {
            self.notes_lock();
        }
        let mut store = UiKeyStore { rec: self.tools.notes_key.clone() };
        let mut rng = self.notes_rng();
        {
            let mut kc = Keychain::new(&mut store, &mut rng);
            kc.forget();
        }
        self.tools.notes_key = store.rec;
        self.tools.message = t0("pnotes.forgotten");
    }

    /// The port's direct "Seal private notes" (the Notes panel of FP14.markupcraft.192): one new sealed blob of the
    /// private notes in memory, kept in `tools.notes_blob`.
    pub fn notes_seal_private(&mut self) {
        let all: Vec<Markup> = self.store.markups.values().cloned().collect();
        let keys = self.cur.page_keys.clone();
        let page_index = |sheet: &str| keys.iter().position(|k| k == sheet);
        let private = all.iter().filter(|m| m.is_private()).count();
        let mut store = UiKeyStore { rec: self.tools.notes_key.clone() };
        let mut rng = self.notes_rng();
        let status = {
            let mut kc = Keychain::new(&mut store, &mut rng);
            if kc.load() != "open" {
                "Private notes locked.".to_string()
            } else {
                match cc_markup::notes::seal_private_on_pages(&all, &self.tools.author, &mut kc, &page_index) {
                    Ok(Some(blob)) => {
                        self.tools.notes_blob = Some(blob);
                        format!("Sealed {private} private note{}.", if private == 1 { "" } else { "s" })
                    }
                    Ok(None) => "No private notes to seal.".to_string(),
                    Err(e) => e,
                }
            }
        };
        self.tools.notes_key = store.rec;
        self.tools.notes_status = status;
    }

    /// The port's direct "Adopt private notes" (FP14.markupcraft.194): open the host store's blobs for the uid.
    pub fn notes_adopt_from_uid(&mut self) {
        let Some(uid) = self.tools.notes_uid.clone() else { return };
        let mut store = UiKeyStore { rec: self.tools.notes_key.clone() };
        let mut rng = self.notes_rng();
        let status = {
            let mut kc = Keychain::new(&mut store, &mut rng);
            if kc.load() != "open" {
                "Private notes locked.".to_string()
            } else {
                let page_keys = self.cur.page_keys.clone();
                let (add, left) = {
                    let mut host = UiHost(&mut self.tools.notes_host);
                    cc_markup::notes::adopt_from_host_on_pages(&kc, &mut host, &uid, &page_keys)
                };
                let add: Vec<Markup> = add.into_iter().filter(|m| !self.store.markups.contains_key(&m.id)).collect();
                let n = add.len();
                if n > 0 {
                    self.store.load(add, Vec::new(), Vec::new(), None, None);
                }
                if n > 0 {
                    format!("Private notes opened: {n}.")
                } else if left.is_empty() {
                    "No private notes to open.".to_string()
                } else {
                    format!("{} blobs could not be opened.", left.len())
                }
            }
        };
        self.tools.notes_key = store.rec;
        self.tools.notes_status = status;
    }

    /// The port's direct "File private notes" (FP14.markupcraft.193): seal them and hand the blobs to the in-memory
    /// host store under a new 32-hex uid.
    pub fn notes_file_private(&mut self) {
        let all: Vec<Markup> = self.store.markups.values().cloned().collect();
        let mut store = UiKeyStore { rec: self.tools.notes_key.clone() };
        let mut rng = self.notes_rng();
        let status = {
            let mut kc = Keychain::new(&mut store, &mut rng);
            if kc.load() != "open" {
                Some("Private notes locked.".to_string())
            } else {
                let uid0 = self.tools.notes_uid.clone();
                let author = self.tools.author.clone();
                let stored = uid0.as_ref().and_then(|u| self.tools.notes_host.get(u)).cloned().unwrap_or_default();
                let mut seq = self.tools.notes_host_seq;
                let mut new_uid = || {
                    seq += 1;
                    format!("{seq:032x}")
                };
                let mut host = UiHost(&mut self.tools.notes_host);
                let out = cc_markup::notes::pack_for_host(&all, &author, &mut kc, &[], &stored, &mut host, uid0, &mut new_uid);
                self.tools.notes_host_seq = seq;
                match out {
                    Ok(p) => {
                        self.tools.notes_uid = p.uid;
                        Some(if p.filed {
                            "Private notes filed with the host.".to_string()
                        } else {
                            "No private notes to file.".to_string()
                        })
                    }
                    Err(e) => Some(e),
                }
            }
        };
        self.tools.notes_key = store.rec;
        if let Some(s) = status {
            self.tools.notes_status = s;
        }
    }

    /// Submit the open prompt (`ensureOpen` / `openMore` / `forget`): Ok(true) closes it, Ok(false) keeps it open
    /// with `error` set (a short/mismatched/wrong passphrase).
    fn notes_prompt_submit(&mut self, p: &mut NotesPrompt) -> bool {
        match p.mode {
            PromptMode::Forget => {
                self.notes_forget_keys();
                true
            }
            PromptMode::Setup | PromptMode::Unlock => {
                if utf16_len(&p.pass) < MIN_PASS {
                    p.error = t("pnotes.pass.short", &[("n", Fill::N(MIN_PASS as f64))]);
                    return false;
                }
                if p.mode == PromptMode::Setup && p.again != p.pass {
                    p.error = t0("pnotes.pass.differ");
                    return false;
                }
                self.tools.notes_status = t0("pnotes.working");
                let blobs = self.notes_all_blobs();
                let (rec, res_ok, adopt_n) = {
                    let mut store = UiKeyStore { rec: self.tools.notes_key.clone() };
                    let mut rng = self.notes_rng();
                    let mut kc = Keychain::new(&mut store, &mut rng);
                    kc.load();
                    let r = kc.unlock(&p.pass, p.remember, &blobs);
                    let ok = r.get("ok").and_then(Value::as_bool) == Some(true);
                    let n = if ok { self.notes_adopt_all(&kc) } else { 0 };
                    (store.rec, ok, n)
                };
                self.tools.notes_key = rec;
                if !res_ok {
                    self.tools.notes_status = t0("pnotes.pass.wrong");
                    p.error = t0("pnotes.pass.wrong");
                    return false;
                }
                self.tools.notes_status =
                    if adopt_n > 0 { t("pnotes.opened", &[("n", Fill::N(adopt_n as f64))]) } else { t0("pnotes.ready") };
                match std::mem::replace(&mut p.then, PromptThen::None) {
                    PromptThen::NewPrivate => {
                        self.notes_set_default_scope("private");
                    }
                    PromptThen::ScopePrivate(ids) => {
                        self.notes_set_scope(&ids, "private");
                    }
                    PromptThen::None => {}
                }
                true
            }
            PromptMode::More => {
                self.tools.notes_status = t0("pnotes.working");
                let blobs = self.notes_all_blobs();
                let (rec, added, adopt_n) = {
                    let mut store = UiKeyStore { rec: self.tools.notes_key.clone() };
                    let mut rng = self.notes_rng();
                    let mut kc = Keychain::new(&mut store, &mut rng);
                    kc.load();
                    let added = kc.add_passphrase(&p.pass, &blobs);
                    let n = if added > 0 { self.notes_adopt_all(&kc) } else { 0 };
                    (store.rec, added, n)
                };
                self.tools.notes_key = rec;
                let _ = added;
                self.tools.notes_status =
                    if adopt_n > 0 { t("pnotes.opened", &[("n", Fill::N(adopt_n as f64))]) } else { t0("pnotes.more.none") };
                true
            }
        }
    }

    /// The passphrase / forget dialog (`ensureOpen`'s dialog, `openMore`, `forget`), drawn over the sheet.
    pub fn notes_dialog(&mut self, ctx: &egui::Context) {
        let Some(prompt) = self.tools.notes_prompt.take() else { return };
        let setup = prompt.mode == PromptMode::Setup;
        let more = prompt.mode == PromptMode::More;
        let forget = prompt.mode == PromptMode::Forget;
        let (title, text, ok) = match prompt.mode {
            PromptMode::Setup => (t0("pnotes.setup.title"), t0("pnotes.setup.text"), t0("pnotes.setup.ok")),
            PromptMode::Unlock => (t0("pnotes.unlock.title"), t0("pnotes.unlock.text"), t0("pnotes.unlock.ok")),
            PromptMode::More => (t0("pnotes.more.title"), t0("pnotes.more.text"), t0("pnotes.unlock.ok")),
            PromptMode::Forget => (t0("pnotes.forget.title"), t0("pnotes.forget.text"), t0("pnotes.forget.ok")),
        };
        let mut close = false;
        let mut submit = false;
        let mut prompt = prompt;
        crate::shell::Dialog::new(title).collapsible(false).show(ctx, |ui| {
            ui.label(RichText::new(text).small());
            if !forget {
                ui.label(RichText::new(t0("pnotes.pass.label")).small());
                ui.add(egui::TextEdit::singleline(&mut prompt.pass).password(true).desired_width(240.0));
                if setup {
                    ui.label(RichText::new(t0("pnotes.pass.again")).small());
                    ui.add(egui::TextEdit::singleline(&mut prompt.again).password(true).desired_width(240.0));
                }
                if !more {
                    ui.checkbox(&mut prompt.remember, t0("pnotes.pass.remember"));
                }
                if setup {
                    ui.label(RichText::new(t0("pnotes.pass.warn")).small());
                } else if !more {
                    ui.label(RichText::new(t0("pnotes.pass.remember.note")).small());
                }
                if !prompt.error.is_empty() {
                    ui.label(RichText::new(&prompt.error).small().color(ui.visuals().error_fg_color));
                }
            }
            crate::shell::foot(ui, |ui| {
                if ui.add(crate::shell::Btn::new(t0("dlg.cancel"))).clicked() {
                    close = true;
                }
                let clicked =
                    if forget { ui.add(crate::shell::Btn::new(ok)).clicked() } else { ui.add(crate::shell::Btn::primary(ok)).clicked() };
                if clicked {
                    submit = true;
                }
            });
        });
        if close {
            self.tools.notes_prompt = None;
            return;
        }
        if submit {
            if self.notes_prompt_submit(&mut prompt) {
                self.tools.notes_prompt = None;
                return;
            }
        }
        if self.tools.notes_prompt.is_none() {
            self.tools.notes_prompt = Some(prompt);
        }
    }

    /// The Notes tab's `pnotes` block (`installNotes`'s box, the section at the top of the Notes tab): the Show notes
    /// switch, what new markups are, Show the pasteboard / Snapshot to the pasteboard, the private-notes state and
    /// its buttons, the "Sending this file" words and the list of the open files' notes.
    pub fn notes_pnotes_panel(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        let state = self.notes_keychain_state();
        let mine: Vec<Markup> =
            self.store.everything().into_iter().filter(|m| m.kind != "foreign" && !self.is_shared_markup(m)).cloned().collect();
        let n_private = mine.iter().filter(|m| m.is_private()).count();
        let mut shown = self.store.notes_shown;
        let mut act: Option<PnotesAct> = None;

        if ui.checkbox(&mut shown, t0("pnotes.show")).changed() {
            act = Some(PnotesAct::Toggle(shown));
        }
        ui.label(RichText::new(t0("pnotes.about")).small().color(tok.text_dim));
        ui.label(RichText::new(t0("pnotes.new.label")).small());
        let cur_scope = self.store.default_scope.clone().unwrap_or_default();
        egui::ComboBox::from_id_salt("mc-pn-new").selected_text(scope_label(&cur_scope)).show_ui(ui, |ui| {
            for v in ["", "note", "private"] {
                if ui.selectable_label(cur_scope == v, scope_label(v)).clicked() && cur_scope != v {
                    act = Some(PnotesAct::NewScope(v));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::shell::Btn::new(t0("pnotes.board"))).clicked() {
                act = Some(PnotesAct::Board);
            }
            if ui.add(crate::shell::Btn::new(t0("pnotes.snapshot"))).clicked() {
                act = Some(PnotesAct::Snapshot);
            }
        });
        ui.label(RichText::new(t0("pnotes.private.h")).strong().color(tok.text_strong));
        let state_text = t(&format!("pnotes.state.{state}"), &[("n", Fill::N(n_private as f64))]);
        ui.label(RichText::new(state_text).small().color(tok.text_dim));
        ui.horizontal_wrapped(|ui| {
            if state != "open" {
                let label = t0(if state == "off" { "pnotes.setup.btn" } else { "pnotes.unlock.btn" });
                if ui.add(crate::shell::Btn::primary(label)).clicked() {
                    act = Some(PnotesAct::Unlock);
                }
            }
            if state == "open" {
                if ui.add(crate::shell::Btn::new(t0("pnotes.lock.btn"))).clicked() {
                    act = Some(PnotesAct::Lock);
                }
                if ui.add(crate::shell::Btn::new(t0("pnotes.more.btn"))).clicked() {
                    act = Some(PnotesAct::More);
                }
            }
            if state != "off" && ui.add(crate::shell::Btn::new(t0("pnotes.forget.btn"))).clicked() {
                act = Some(PnotesAct::Forget);
            }
        });
        ui.label(RichText::new(t0("pnotes.send.h")).strong().color(tok.text_strong));
        ui.label(RichText::new(t0("pnotes.send.note")).small().color(tok.text_dim));
        // 0.16.0 save-ui.js saveClean: the "Save a clean copy" button (0.9 NOTES.1), after the "Sending this file" words
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::shell::Btn::new(t0("pnotes.clean"))).clicked() {
                act = Some(PnotesAct::Clean);
            }
        });
        ui.label(RichText::new(t0("pnotes.list.h")).strong().color(tok.text_strong));
        if mine.is_empty() {
            ui.label(RichText::new(t0("pnotes.list.empty")).small().color(tok.text_dim));
        }
        for m in &mine {
            let raw = if !m.text.is_empty() {
                m.text.clone()
            } else if !m.label.is_empty() {
                m.label.clone()
            } else if !m.comment.is_empty() {
                m.comment.clone()
            } else {
                cc_markup::model::type_name(&m.kind)
            };
            let text: String = raw.chars().take(80).collect();
            let title = self.notes_sheet_title(m.sheet());
            let row = if title.is_empty() { text } else { format!("{text} — {title}") };
            if ui.selectable_label(false, row).clicked() {
                act = Some(PnotesAct::Jump(m.id.clone()));
            }
        }
        match act {
            Some(PnotesAct::Toggle(on)) => self.notes_toggle(Some(on)),
            Some(PnotesAct::NewScope(v)) => {
                self.notes_set_default_scope(v);
            }
            Some(PnotesAct::Board) => self.notes_show_board(),
            Some(PnotesAct::Snapshot) => {
                let key = self.sheet_key();
                self.tools.set_tool(&mut self.store, &key, "areacopy");
                self.area_sync();
            }
            Some(PnotesAct::Unlock) => self.open_notes_prompt(PromptThen::None),
            Some(PnotesAct::Lock) => self.notes_lock(),
            Some(PnotesAct::More) => {
                self.tools.notes_prompt = Some(NotesPrompt::new(PromptMode::More, PromptThen::None));
            }
            Some(PnotesAct::Forget) => {
                self.tools.notes_prompt = Some(NotesPrompt::new(PromptMode::Forget, PromptThen::None));
            }
            Some(PnotesAct::Clean) => {
                if let Err(e) = self.save_clean() {
                    self.tools.message = e;
                }
            }
            Some(PnotesAct::Jump(id)) => {
                if !self.store.notes_shown {
                    self.notes_toggle(Some(true));
                }
                if let Err(e) = self.jump_to(&id) {
                    self.tools.message = e;
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank() -> Vec<u8> {
        cc_io_markup::pages::blank_pdf(Some(&json!({ "paper": "letter", "grid": "none", "pages": 1 })), "", 0.0)
    }

    fn fresh() -> PdfView {
        let mut v = PdfView::open("a.pdf", &blank()).unwrap();
        v.set_zoom(1.0);
        v.clock = Some(1_791_806_400_000.0);
        v
    }

    fn add(v: &mut PdfView, fields: Value) -> String {
        let f = fields.as_object().cloned().unwrap_or_default();
        v.store.change("add", |tx| Ok(tx.add_fields(&f)?.id)).unwrap_or_default()
    }

    fn unlock(v: &mut PdfView, pass: &str) {
        let mut p = NotesPrompt::new(PromptMode::Setup, PromptThen::None);
        p.pass = pass.into();
        p.again = pass.into();
        assert!(v.notes_prompt_submit(&mut p), "the passphrase unlocks");
    }

    const PASS: &str = "correct horse battery staple";

    #[test]
    fn scope_control_asks_for_the_passphrase_then_sets_the_scope() {
        let mut v = fresh();
        let id = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[10.0,10.0,50.0,40.0]}));
        // private asks for the passphrase first (setup: the keychain was never set up here)
        assert!(!v.notes_set_scope(&[id.clone()], "private"));
        let p = v.tools.notes_prompt.take().unwrap();
        assert_eq!(p.mode, PromptMode::Setup);
        assert_eq!(p.then, PromptThen::ScopePrivate(vec![id.clone()]));
        assert!(v.store.get(&id).is_some_and(|m| m.scope.is_none()), "nothing changed yet");
        // a short passphrase and two that differ keep the dialog open with its words
        let mut p2 = p.clone();
        p2.pass = "short".into();
        assert!(!v.notes_prompt_submit(&mut p2));
        assert_eq!(p2.error, t("pnotes.pass.short", &[("n", Fill::N(10.0))]));
        p2.pass = PASS.into();
        p2.again = "correct horse battery staplf".into();
        assert!(!v.notes_prompt_submit(&mut p2));
        assert_eq!(p2.error, t0("pnotes.pass.differ"));
        p2.again = PASS.into();
        assert!(v.notes_prompt_submit(&mut p2));
        assert_eq!(v.notes_keychain_state(), "open");
        assert_eq!(v.store.get(&id).and_then(|m| m.scope.as_deref()), Some("private"));
        assert_eq!(v.store.undo_stack.last().map(|s| s.label.clone()), Some(t0("pnotes.undo")));
        assert!(v.store.notes_shown);
        // a regular markup clears the scope, one undo step again
        assert!(v.notes_set_scope(&[id.clone()], "regular"));
        assert!(v.store.get(&id).is_some_and(|m| m.scope.is_none()));
        // a locked markup is left alone; nothing editable → false
        let locked = add(&mut v, json!({"sheet":"f1:0","type":"rect","locked":true,"rect":[60.0,60.0,70.0,70.0]}));
        assert!(!v.notes_set_scope(&[locked.clone()], "note"));
        assert!(v.store.get(&locked).is_some_and(|m| m.scope.is_none()));
        assert!(!v.notes_set_scope(&[], "note"));
        // scope control's values: all agree → that value, else mixed
        let a = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[0.0,0.0,1.0,1.0]}));
        let b = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[0.0,0.0,2.0,2.0]}));
        assert!(v.notes_set_scope(&[a, b], "note"));
        assert!(v.store.every_on("f1:0").iter().filter(|m| m.scope.as_deref() == Some("note")).count() == 2);
    }

    #[test]
    fn new_markups_take_the_default_scope_and_the_show_notes_switch_hides_them() {
        let mut v = fresh();
        unlock(&mut v, PASS);
        assert!(v.notes_set_default_scope("private"));
        assert_eq!(v.store.default_scope.as_deref(), Some("private"));
        assert_eq!(v.tools.message, t0("pnotes.new.private"));
        let id = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[10.0,10.0,20.0,20.0]}));
        assert_eq!(v.store.get(&id).and_then(|m| m.scope.as_deref()), Some("private"));
        assert!(v.notes_set_default_scope("regular"));
        assert!(v.store.default_scope.is_none());
        assert_eq!(v.tools.message, t0("pnotes.new.regular"));
        assert!(v.notes_set_default_scope("bogus"), "an unknown value is regular");
        // hiding notes clears the selection, hides the note and its tag
        v.tools.sel = vec![id.clone()];
        v.notes_toggle(Some(false));
        assert!(!v.store.notes_shown);
        assert!(v.tools.sel.is_empty());
        assert_eq!(v.tools.message, t0("pnotes.hidden"));
        let m = v.store.get(&id).cloned().unwrap();
        assert!(!v.store.shown(&m));
        assert!(v.note_tag_items().is_empty());
        // the switch keeps the prefs' value: off stores "0"
        assert_eq!(v.notes_prefs(), json!("0"));
        v.notes_load_prefs(&json!({"notesShown": "0"}));
        assert!(!v.store.notes_shown);
        v.notes_load_prefs(&json!({}));
        assert!(v.store.notes_shown, "the default is shown");
        v.notes_toggle(None);
        assert!(!v.store.notes_shown, "toggle flips");
        assert_eq!(v.tools.message, t0("pnotes.hidden"));
    }

    #[test]
    fn pasteboard_boxes_the_notes_and_snapshots_sit_beside_the_sheet() {
        let mut v = fresh();
        v.view_size = Some(egui::Vec2::new(900.0, 700.0));
        let view = v.cur.page_views.get(v.page).map(|(x, _)| *x).unwrap();
        // a regular markup on the sheet, a note wholly beside it
        let shared = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[10.0,10.0,50.0,40.0]}));
        let note =
            add(&mut v, json!({"sheet":"f1:0","type":"rect","scope":"note","rect":[view[2] + 300.0, 100.0, view[2] + 360.0, 140.0]}));
        let s = v.store.get(&shared).cloned().unwrap();
        let n = v.store.get(&note).cloned().unwrap();
        assert!(!v.off_page(&s));
        assert!(v.is_shared_markup(&s));
        assert!(v.off_page(&n));
        assert!(!v.is_shared_markup(&n), "a markup wholly on the pasteboard counts as a note");
        let b = v.notes_board_box().unwrap();
        assert!((b[2] - (view[2] + 360.0)).abs() < 1e-6, "the note stretched the box: {b:?}");
        assert!(b[0] <= view[0] && b[1] <= view[1] && b[3] >= view[3]);
        // show the pasteboard: notes show, the view centres on the box at 95 %
        v.store.notes_shown = false;
        v.notes_show_board();
        assert!(v.store.notes_shown);
        assert!(v.zoom > 0.0 && v.zoom.is_finite(), "zoom {}", v.zoom);
        assert!(v.fitted);
        // a snapshot: beside the sheet at its size on paper, under what is already there, a note by default
        v.tools.author = "Sam".into();
        let clip = json!({"px":[10.0,20.0],"ptPerPx":2.0,"src":"data:image/png;base64,AAAA"});
        let made = v.notes_place_snapshot(&clip).unwrap();
        assert_eq!(made.kind, "image");
        assert_eq!(made.scope.as_deref(), Some("note"));
        assert_eq!(made.author, "Sam");
        let r = made.rect.unwrap();
        assert!((r[0] - (view[2] + 18.0)).abs() < 1e-6);
        assert!((r[2] - r[0] - 20.0).abs() < 1e-6);
        assert!((r[3] - r[1] - 40.0).abs() < 1e-6);
        assert!((r[3] - (100.0 - 18.0)).abs() < 1e-6, "under the note already beside the sheet: {r:?}");
        assert_eq!(v.tools.message, t0("pnotes.snapshot.done"));
        // "New markups are private notes": the snapshot is private; a null clip makes nothing
        v.store.default_scope = Some("private".into());
        let made2 = v.notes_place_snapshot(&clip).unwrap();
        assert_eq!(made2.scope.as_deref(), Some("private"));
        assert!(v.notes_place_snapshot(&Value::Null).is_none());
        // Shift+H's toggle and the `markup.notes` commands
        assert_eq!(v.notes_act("unknown"), Err(format!("markup.notes: unknown action unknown ({NOTES_ACTIONS})")));
        v.notes_act("open").unwrap();
        assert_eq!(v.tab, "notes");
        v.notes_act("close").unwrap();
        assert_eq!(v.tab, "props");
        v.notes_act("shown:on").unwrap();
        assert!(v.store.notes_shown);
    }

    #[test]
    fn tags_are_painted_for_notes_only_and_the_list_leaves_out_foreign_ones() {
        let mut v = fresh();
        let _regular = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[10.0,10.0,50.0,40.0]}));
        let note = add(&mut v, json!({"sheet":"f1:0","type":"note","scope":"note","rect":[100.0,100.0,140.0,160.0]}));
        let private = add(&mut v, json!({"sheet":"f1:0","type":"note","scope":"private","rect":[200.0,100.0,240.0,160.0]}));
        let foreign = add(&mut v, json!({"sheet":"f1:0","type":"foreign","rect":[300.0,100.0,340.0,160.0]}));
        let tags = v.note_tag_items();
        assert_eq!(tags.len(), 2, "{tags:?}");
        assert!(tags.iter().all(|t| t.text == t0("pnotes.tag.note") || t.text == t0("pnotes.tag.private")));
        assert_eq!(tags.iter().filter(|t| t.private).count(), 1);
        assert!(tags.iter().all(|t| t.x.is_finite() && t.y.is_finite() && t.x > 0.0));
        // tags hide with the Show notes switch
        v.store.notes_shown = false;
        assert!(v.note_tag_items().is_empty());
        v.store.notes_shown = true;
        // the list: every markup that is not foreign and not shared
        let mine: Vec<&Markup> = v.store.everything().into_iter().filter(|m| m.kind != "foreign" && !v.is_shared_markup(m)).collect();
        let ids: Vec<&str> = mine.iter().map(|m| m.id.as_str()).collect();
        assert!(ids.contains(&note.as_str()) && ids.contains(&private.as_str()));
        assert!(!ids.contains(&foreign.as_str()));
        assert_eq!(mine.len(), 2);
        // the sheet's title is the list's right-hand words
        let _ = v.notes_sheet_title("f1:0");
        assert_eq!(v.notes_sheet_title("no:such"), "");
    }

    #[test]
    fn lock_seals_private_notes_and_unlocking_adopts_their_sheet_back() {
        let mut v = fresh();
        unlock(&mut v, PASS);
        let priv_id = add(&mut v, json!({"sheet":"f1:0","type":"note","scope":"private","text":"secret","rect":[10.0,10.0,20.0,20.0]}));
        let _reg = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[30.0,30.0,40.0,40.0]}));
        v.store.default_scope = Some("private".into());
        v.tools.sel = vec![priv_id.clone()];
        v.notes_lock();
        assert!(v.store.markups.values().all(|m| !m.is_private()), "private notes leave memory");
        assert_eq!(v.tools.notes_sealed.len(), 1, "their sealed blob is kept");
        assert_eq!(v.notes_keychain_state(), "locked");
        assert!(v.store.undo_stack.is_empty() && v.store.redo_stack.is_empty(), "undo history is cleared");
        assert!(v.store.default_scope.is_none());
        assert!(v.tools.sel.is_empty());
        assert_eq!(v.tools.message, t0("pnotes.locked"));
        // unlocking adopts the sealed blob onto its sheet
        let mut p = NotesPrompt::new(PromptMode::Unlock, PromptThen::None);
        p.pass = PASS.into();
        assert!(v.notes_prompt_submit(&mut p));
        assert_eq!(v.notes_keychain_state(), "open");
        let adopted: Vec<&Markup> = v.store.markups.values().filter(|m| m.is_private()).collect();
        assert_eq!(adopted.len(), 1);
        assert_eq!(adopted[0].sheet(), "f1:0");
        assert_eq!(adopted[0].text, "secret");
        assert!(v.tools.notes_sealed.is_empty(), "the blob was opened");
        assert_eq!(v.tools.notes_status, t("pnotes.opened", &[("n", Fill::N(1.0))]));
        // forgetting the keys on this device: the state goes back to off
        let mut f = NotesPrompt::new(PromptMode::Forget, PromptThen::None);
        assert!(v.notes_prompt_submit(&mut f));
        assert_eq!(v.notes_keychain_state(), "off");
        assert!(v.tools.notes_key.is_none());
        assert_eq!(v.tools.message, t0("pnotes.forgotten"));
    }

    #[test]
    fn notes_tab_block_and_dialogs_draw() {
        let mut v = fresh();
        v.tools.author = "Sam".into();
        let tok = crate::theme::Tokens::preset(crate::theme::Preset::Light);
        let ctx = egui::Context::default();
        let draw = |v: &mut PdfView| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| v.notes_pnotes_panel(ui, &tok));
                v.notes_dialog(ui.ctx());
            });
            out.textures_delta.clear();
        };
        draw(&mut v);
        // a note in the list, the setup prompt and the forget question
        let id = add(&mut v, json!({"sheet":"f1:0","type":"note","scope":"note","text":"look at this","rect":[10.0,10.0,40.0,40.0]}));
        v.tools.notes_prompt = Some(NotesPrompt::new(PromptMode::Setup, PromptThen::None));
        draw(&mut v);
        v.tools.notes_prompt = Some(NotesPrompt::new(PromptMode::Forget, PromptThen::None));
        draw(&mut v);
        // the Properties scope control draws for one markup and for several
        let props = |v: &mut PdfView| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                v.props_panel(ui, &tok);
            });
            out.textures_delta.clear();
        };
        v.tools.sel = vec![id.clone()];
        props(&mut v);
        let id2 = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[50.0,50.0,60.0,60.0]}));
        v.tools.sel = vec![id, id2];
        props(&mut v);
    }

    #[test]
    fn wrong_passphrase_keeps_the_dialog_with_its_words_and_a_new_private_scope_waits_for_unlock() {
        let mut v = fresh();
        unlock(&mut v, PASS);
        // set the default scope, lock, then ask for private: it is unlocked first, then applied
        assert!(v.notes_set_default_scope("note"));
        v.notes_lock();
        v.store.default_scope = None;
        assert_eq!(v.notes_keychain_state(), "locked");
        assert!(!v.notes_set_default_scope("private"));
        let p = v.tools.notes_prompt.take().unwrap();
        assert_eq!(p.mode, PromptMode::Unlock);
        assert_eq!(p.then, PromptThen::NewPrivate);
        let mut p2 = p.clone();
        p2.pass = "not the right passphrase".into();
        assert!(!v.notes_prompt_submit(&mut p2));
        assert_eq!(p2.error, t0("pnotes.pass.wrong"));
        assert_eq!(v.tools.notes_status, t0("pnotes.pass.wrong"));
        assert_eq!(v.notes_keychain_state(), "locked");
        p2.pass = PASS.into();
        assert!(v.notes_prompt_submit(&mut p2));
        assert_eq!(v.store.default_scope.as_deref(), Some("private"));
        assert_eq!(v.tools.message, t0("pnotes.new.private"));
    }
}
