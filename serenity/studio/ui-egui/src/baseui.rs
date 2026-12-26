//! `base-ui.js` of 0.16.0 (0.6 DF.14): the Page content tool — select and change the page's own lines, pictures and
//! text, not markups. The engines are `cc_io_markup::{base_content, base_edit, base_fonts}` and the content clip.
//!
//! MRK-003 landed the Content tool's state machine (click / Shift-click / window and crossing box select, hover, move,
//! resize by the eight grips, arrow-key nudge, delete, edit points, put back as it was, put the page back, edit words),
//! its overlay geometry and its Properties panel, with each edit one `Store::change` step through `tx.set_base` in
//! `cc_markup::model` (so Undo / Redo / put-back share the markups' history), and the working copy rebuilt from the
//! original bytes + every sheet's edits (`build_working`) for the view and Save.
//!
//! MRK-004 is slice 2 of 2: copy / cut / paste / duplicate of page content (`content-clip.js` `copyContent` /
//! `isolateState` in `cc_io_markup::base_edit`, `pasteContent` in `cc_markup::content_clip`), Replace picture (the
//! host's picture picker), Save as a stamp (`stampTool` with a content clip) and the Copy / Stamp buttons, Put markups
//! into the page (`contentFromList` + `putIntoPage`), the `contentKinds` setting persisting in the tools' prefs,
//! autosave `fileState` / `restore`, and the touch tolerances (`touch`).
//!
//! Points are PDF user space; `s` is screen pixels (the JS measures "moved" and window direction on screen), `zoom`
//! screen pixels per PDF point.

use std::collections::{BTreeMap, HashMap};

use crate::markupedit::PASTE_STEP;
use cc_io_markup::base_content::{
    Matrix, ObjEdit, ObjectKind, PageContent, PathSeg, apply, edit_blocker, object_edits, read_page, scale_about, translate,
};
use cc_io_markup::base_edit::{
    BaseState, Node, NodeKind, OutlineItem, ShownItem, ShownKind, box_of, clean_base, empty_base, hit_test, in_rect, is_empty_base,
    move_node, nodes_of, object_geom, outline, shown, with_added, with_delete, with_move, with_nodes, with_patch, with_picture,
};
use cc_io_markup::libdoc::LibDoc;
use cc_io_takeoff::pdfread;
use cc_markup::i18n::{Fill, t, t0};
use cc_markup::model::{Markup, Store, StoreError};
use egui::Color32;
use serde_json::{Map, Value, json};

use crate::theme::Tokens;

/// The kinds the Content tool picks (`KINDS` in base-ui.js).
pub const KINDS: &[&str] = &["shape", "picture", "text"];
/// The eight grips of a page-space box, clockwise from the top left.
pub const GRIPS: &[&str] = &["nw", "n", "ne", "e", "se", "s", "sw", "w"];

/// A grip: its name and page-space point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grip {
    pub key: &'static str,
    pub x: f64,
    pub y: f64,
}

/// `gripsOf(b)`: the 8 grips of a page-space box (`[x0, y0, x1, y1]`).
pub fn grips_of(b: [f64; 4]) -> Vec<Grip> {
    let [x0, y0, x1, y1] = b;
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let at = |k: &str| -> (f64, f64) {
        match k {
            "nw" => (x0, y1),
            "n" => (mx, y1),
            "ne" => (x1, y1),
            "e" => (x1, my),
            "se" => (x1, y0),
            "s" => (mx, y0),
            "sw" => (x0, y0),
            _ => (x0, my),
        }
    };
    GRIPS
        .iter()
        .map(|k| {
            let (x, y) = at(k);
            Grip { key: k, x, y }
        })
        .collect()
}

/// `scaleFor(b, grip, p, keep)`: dragging a grip → a page-space scale about the opposite side (Shift keeps the
/// proportions).
pub fn scale_for(b: [f64; 4], grip: &Grip, p: [f64; 2], keep: bool) -> Matrix {
    let [x0, y0, x1, y1] = b;
    let k = grip.key;
    let ax = if k.contains('w') {
        x1
    } else if k.contains('e') {
        x0
    } else {
        (x0 + x1) / 2.0
    };
    let ay = if k.contains('s') {
        y1
    } else if k.contains('n') {
        y0
    } else {
        (y0 + y1) / 2.0
    };
    let clamp = |v: f64| if v.abs() < 0.01 { if v < 0.0 { -0.01 } else { 0.01 } } else { v };
    let dx = grip.x - ax;
    let dy = grip.y - ay;
    let mut sx = if k.contains('e') || k.contains('w') { clamp((p[0] - ax) / if dx == 0.0 { 1.0 } else { dx }) } else { 1.0 };
    let mut sy = if k.contains('n') || k.contains('s') { clamp((p[1] - ay) / if dy == 0.0 { 1.0 } else { dy }) } else { 1.0 };
    if keep {
        let t1 = if sx == 1.0 && !k.contains('e') && !k.contains('w') { sy } else { sx };
        let t2 = if sy == 1.0 && !k.contains('n') && !k.contains('s') { sx } else { sy };
        let s = t1.abs().max(t2.abs());
        sx = sx.signum() * s;
        sy = sy.signum() * s;
    }
    scale_about(sx, sy, ax, ay)
}

/// One drag in progress.
#[derive(Debug, Clone)]
enum Drag {
    Move { a: [f64; 2], sx: f64, sy: f64, moved: bool, t: Option<Matrix> },
    Scale { grip: Grip, box_: [f64; 4], sx: f64, sy: f64, moved: bool, t: Option<Matrix> },
    Window { a: [f64; 2], b: [f64; 2], sa: [f64; 2], sb: [f64; 2], moved: bool, add: bool },
    Node { key: String, node: Node, sx: f64, sy: f64, moved: bool, live: Option<BTreeMap<usize, Vec<f64>>> },
}

fn drag_moved(d: &Drag) -> bool {
    match d {
        Drag::Move { moved, .. } | Drag::Scale { moved, .. } | Drag::Window { moved, .. } | Drag::Node { moved, .. } => *moved,
    }
}

fn set_moved(d: &mut Drag, m: bool) {
    match d {
        Drag::Move { moved, .. } | Drag::Scale { moved, .. } | Drag::Window { moved, .. } | Drag::Node { moved, .. } => *moved = m,
    }
}

fn drag_start_s(d: &Drag) -> (f64, f64) {
    match d {
        Drag::Move { sx, sy, .. } | Drag::Scale { sx, sy, .. } | Drag::Node { sx, sy, .. } => (*sx, *sy),
        Drag::Window { sa, .. } => (sa[0], sa[1]),
    }
}

/// The content tool's overlay geometry for one frame (page space; the window is screen space).
#[derive(Debug, Clone, Default)]
pub struct BaseOverlay {
    pub hover: Vec<OutlineItem>,
    pub sel: Vec<OutlineItem>,
    pub box_: Option<[f64; 4]>,
    pub grips: Vec<Grip>,
    pub nodes: Vec<Node>,
    /// the shape being re-pointed, drawn with the dragged nodes (page space)
    pub live: Option<Vec<PathSeg>>,
    pub window: Option<([f64; 2], [f64; 2])>,
}

/// One file's page content read once (base-ui.js `files`).
struct FileContent {
    doc: Result<LibDoc, String>,
    blocker: Option<&'static str>,
    why: String,
}

/// The Content tool's state, per open sheet (base-ui.js `createBaseUi`).
pub struct BaseUi {
    /// what to pick (shape / picture / text)
    pub kinds: Vec<String>,
    /// `ctx.touch()`: a finger is in use, so the hit tolerances are wider (`ST.touchMode`)
    pub touch: bool,
    /// the selection, in the order it was made (`selKeys`)
    pub sel: Vec<String>,
    pub sel_sheet: String,
    pub hover: Option<String>,
    pub node_edit: Option<String>,
    drag: Option<Drag>,
    /// the status line's words for the Content tool
    pub message: String,
    /// the Content tool was entered / left (markupcraft.js `setTool`)
    active: bool,
    enter_pending: bool,
    /// the words field asks for focus after a double click on a line of text
    pub focus_words: bool,
    /// the selected text's words being typed: (item key, text)
    words: Option<(String, String)>,
    /// the line width being typed / dragged: (selection signature, value)
    lw_draft: Option<(String, f64)>,
    /// colour fields being typed: id → (value when typing began, text)
    drafts: HashMap<String, (String, String)>,
    /// per file: its page content document or why it cannot be read, and the edit blocker
    files: HashMap<String, FileContent>,
    /// page content by (file id, page index), read once
    pages: HashMap<(String, usize), PageContent>,
    /// the current sheet's shown objects (`listCache`)
    cur_list: Vec<ShownItem>,
    list_key: Option<(String, String, BaseState, String)>,
    /// the current sheet's cleaned edits
    list_state: BaseState,
    cur_file: String,
    cur_page: usize,
    cur_sheet: String,
    cur_blocker: Option<&'static str>,
    cur_why: String,
    /// the Properties panel asked for the selection to be copied / saved as a stamp / its picture replaced
    pub want_copy: bool,
    pub want_stamp: bool,
    pub ask_picture: Option<String>,
    /// the paste ids' counter (`Math.random()`'s part of the id)
    paste_seq: u64,
}

impl Default for BaseUi {
    fn default() -> Self {
        BaseUi {
            kinds: KINDS.iter().map(|s| (*s).to_string()).collect(),
            sel: Vec::new(),
            sel_sheet: String::new(),
            hover: None,
            node_edit: None,
            drag: None,
            message: String::new(),
            active: false,
            enter_pending: false,
            focus_words: false,
            words: None,
            lw_draft: None,
            drafts: HashMap::new(),
            files: HashMap::new(),
            pages: HashMap::new(),
            cur_list: Vec::new(),
            list_key: None,
            list_state: empty_base(),
            cur_file: String::new(),
            cur_page: 0,
            cur_sheet: String::new(),
            cur_blocker: None,
            cur_why: String::new(),
            touch: false,
            want_copy: false,
            want_stamp: false,
            ask_picture: None,
            paste_seq: 0,
        }
    }
}

/// `refusal(why)`: the catalog's words for a refusal reason.
pub fn refusal(why: &str) -> String {
    const KNOWN: &[&str] = &["clip", "across-streams", "text", "flat", "font", "gone", "shading", "picture", "metrics", "paste"];
    if KNOWN.contains(&why) {
        t(&format!("base.refused.{why}"), &[])
    } else {
        t("base.refused.other", &[("why", Fill::S(why.to_string()))])
    }
}

fn blocked_say(blocker: &str, why: &str) -> String {
    if blocker == "unreadable" {
        t("base.blocked.unreadable", &[("why", Fill::S(why.to_string()))])
    } else {
        t(&format!("base.blocked.{blocker}"), &[])
    }
}

fn font_name(fi: &cc_io_markup::base_fonts::FontInfo) -> String {
    let b = if !fi.base.is_empty() { fi.base.as_str() } else { fi.res_name.as_str() };
    let bytes = b.as_bytes();
    let stripped =
        if bytes.len() >= 7 && bytes.get(6) == Some(&b'+') && bytes.get(..6).is_some_and(|h| h.iter().all(|c| c.is_ascii_uppercase())) {
            b.get(7..).unwrap_or("")
        } else {
            b
        };
    if stripped.is_empty() { "?".to_string() } else { stripped.to_string() }
}

fn obj_edit(e: &cc_io_markup::base_edit::BaseEdit) -> ObjEdit {
    ObjEdit {
        t: e.t,
        nodes: e.nodes.as_ref().map(|m| m.iter().map(|(k, v)| (*k, v.clone())).collect()).unwrap_or_default(),
        stroke: e.stroke.clone(),
        fill: e.fill.clone(),
        lw: e.lw,
        del: e.del,
        text: e.text.clone(),
        fb_name: None,
        img_name: None,
        img_w: None,
        img_h: None,
    }
}

fn note(ui: &mut egui::Ui, tok: &Tokens, s: &str) {
    ui.label(egui::RichText::new(s).small().color(tok.text_dim));
}

impl BaseUi {
    fn pc(&self) -> Option<&PageContent> {
        self.pages.get(&(self.cur_file.clone(), self.cur_page))
    }

    fn item(&self, key: &str) -> Option<&ShownItem> {
        self.cur_list.iter().find(|x| x.key == key)
    }

    fn obj_of<'a>(&'a self, it: &ShownItem) -> Option<&'a cc_io_markup::base_content::ContentObject> {
        let pc = self.pc()?;
        let id = it.obj_id?;
        let idx = *pc.by_id.get(&id)?;
        pc.objects.get(idx)
    }

    /// The selected shown items, in list order (base-ui.js `selected(c)`).
    pub fn selected(&self) -> Vec<&ShownItem> {
        self.cur_list.iter().filter(|x| self.sel.contains(&x.key)).collect()
    }

    /// The current blocker's words, when there is one.
    pub fn blocker_text(&self) -> String {
        self.cur_blocker.map(|b| blocked_say(b, &self.cur_why)).unwrap_or_default()
    }

    pub fn entries(&self) -> usize {
        self.cur_list.len()
    }

    /// `tol()`: how near the pointer must be to pick an object (5 px, or 14 with a finger).
    fn tol(&self, zoom: f64) -> f64 {
        (if self.touch { 14.0 } else { 5.0 }) / zoom
    }

    /// The current blocker, when the page cannot be edited.
    pub fn cur_blocker(&self) -> Option<&'static str> {
        self.cur_blocker
    }

    /// Select these keys (`baseUi.select(keys)`).
    pub fn select(&mut self, keys: Vec<String>) {
        self.sel = keys;
    }

    /// `current()` + `pageOf` + `shown`: read the file / page content once, keep the shown list when nothing changed,
    /// enter / leave on the tool switch, clear the selection on a sheet change.
    #[allow(clippy::too_many_arguments)]
    pub fn sync(&mut self, file_id: &str, bytes: &[u8], page: usize, sheet: &str, store: &Store, content_tool: bool) {
        if content_tool && !self.active {
            self.active = true;
            self.node_edit = None;
            self.enter_pending = true;
        }
        if !content_tool {
            if self.active {
                self.active = false;
                self.leave();
            }
            return;
        }
        if self.sel_sheet != sheet {
            self.sel_sheet = sheet.to_string();
            self.sel.clear();
            self.node_edit = None;
            self.hover = None;
            self.drag = None;
        }
        if !self.files.contains_key(file_id) {
            let fc = match LibDoc::parse(bytes) {
                Ok(doc) => {
                    let blocker = edit_blocker(&doc);
                    FileContent { doc: Ok(doc), blocker, why: String::new() }
                }
                Err(e) => FileContent { doc: Err(e.clone()), blocker: Some("unreadable"), why: e },
            };
            self.files.insert(file_id.to_string(), fc);
        }
        let (blocker, why) = {
            let fc = self.files.get(file_id);
            (fc.and_then(|f| f.blocker), fc.map(|f| f.why.clone()).unwrap_or_default())
        };
        self.cur_file = file_id.to_string();
        self.cur_page = page;
        self.cur_sheet = sheet.to_string();
        if let Some(b) = blocker {
            self.cur_blocker = Some(b);
            self.cur_why = why;
            self.cur_list.clear();
            self.list_state = empty_base();
            self.list_key = None;
            if self.enter_pending {
                self.enter_pending = false;
                self.message = blocked_say(b, &self.cur_why);
            }
            return;
        }
        self.cur_blocker = None;
        self.cur_why.clear();
        if !self.pages.contains_key(&(file_id.to_string(), page)) {
            let read = match self.files.get(file_id).and_then(|f| f.doc.as_ref().ok()) {
                Some(doc) => read_page(doc, page),
                None => Err("no document".to_string()),
            };
            match read {
                Ok(pc) => {
                    self.pages.insert((file_id.to_string(), page), pc);
                }
                Err(e) => {
                    self.cur_blocker = Some("unreadable");
                    self.cur_why = e;
                    self.cur_list.clear();
                    self.list_key = None;
                    if self.enter_pending {
                        self.enter_pending = false;
                        self.message = blocked_say("unreadable", &self.cur_why);
                    }
                    return;
                }
            }
        }
        let st = store.base.get(sheet).map(clean_base).unwrap_or_else(empty_base);
        let kinds_key = self.kinds.join(",");
        let stale = self.list_key.as_ref().is_none_or(|(k1, k2, k3, k4)| k1 != sheet || k2 != file_id || *k3 != st || k4 != &kinds_key);
        if stale {
            let kinds: Vec<&str> = self.kinds.iter().map(String::as_str).collect();
            self.cur_list = match self.pages.get(&(file_id.to_string(), page)) {
                Some(pc) => shown(pc, Some(&st), &kinds),
                None => Vec::new(),
            };
            self.list_state = st;
            self.list_key = Some((sheet.to_string(), file_id.to_string(), self.list_state.clone(), kinds_key));
        }
        if self.enter_pending {
            self.enter_pending = false;
            self.node_edit = None;
            self.message = t0("base.hint");
        }
    }

    /// Leaving the Content tool (`setTool` → `leave`): no selection, point editing, hover or drag.
    pub fn leave(&mut self) {
        self.sel.clear();
        self.node_edit = None;
        self.hover = None;
        self.drag = None;
        self.words = None;
    }

    /// `cancel()` (pointercancel): drop a drag in progress.
    pub fn cancel(&mut self) {
        if self.drag.is_some() {
            self.drag = None;
        }
    }

    fn grip_at(&self, p: [f64; 2], zoom: f64) -> Option<Grip> {
        if self.sel.is_empty() || self.node_edit.is_some() {
            return None;
        }
        let sel = self.selected();
        let b = box_of(&sel)?;
        let r = if self.touch { 16.0 } else { 6.0 } / zoom;
        grips_of(b).into_iter().find(|g| (g.x - p[0]).abs() <= r && (g.y - p[1]).abs() <= r)
    }

    /// `trial(c, keys, next)`: would these objects' edits write? → the reason, or None (a dry run of Save).
    pub fn trial(&self, keys: &[String], next: &BaseState) -> Option<String> {
        let pc = self.pc()?;
        let page = pc.contents.get("page");
        for k in keys {
            if k.starts_with("a:") {
                continue;
            }
            let Some(&idx) = pc.by_key.get(k) else {
                return Some("gone".to_string());
            };
            let Some(obj) = pc.objects.get(idx) else {
                return Some("gone".to_string());
            };
            let oe = match next.o.get(k) {
                Some(e) => obj_edit(e),
                None => ObjEdit::default(),
            };
            let r = object_edits(pc, obj, &oe);
            if let Some(w) = r.refused {
                return Some(w);
            }
            for ed in &r.edits {
                if ed.key == "page" {
                    let within = page.is_some_and(|pg| pg.segments.iter().any(|g| ed.s >= g.s && ed.e <= g.e));
                    if !within {
                        return Some("across-streams".to_string());
                    }
                }
            }
        }
        None
    }

    /// `commit(c, label, keys, next)`: the dry run, then one undo step (or the refusal in the status line).
    fn commit(&mut self, store: &mut Store, label: &str, keys: &[String], next: BaseState) -> bool {
        if let Some(why) = self.trial(keys, &next) {
            self.message = refusal(&why);
            return false;
        }
        let sheet = self.cur_sheet.clone();
        let v = next.to_json();
        let r: Result<(), StoreError> = store.change(label, |tx| {
            tx.set_base(&sheet, Some(&v));
            Ok(())
        });
        if r.is_ok() {
            self.list_state = next;
            self.list_key = None;
            return true;
        }
        false
    }

    fn patch(&mut self, store: &mut Store, keys: &[String], patch: Value, label: String) -> bool {
        let st = self.list_state.clone();
        let next = with_patch(Some(&st), keys, &patch);
        self.commit(store, &label, keys, next)
    }

    fn style_label(n: usize) -> String {
        t("base.undo.style", &[("n", Fill::N(n as f64))])
    }

    fn style_key(&self, p: [f64; 2], zoom: f64) -> Option<Grip> {
        if self.cur_blocker.is_some() {
            return None;
        }
        self.grip_at(p, zoom)
    }

    // ---- pointer ----

    /// `down(p, sx, sy, e)`.
    #[allow(clippy::too_many_arguments)]
    pub fn down(
        &mut self,
        file_id: &str,
        bytes: &[u8],
        page: usize,
        sheet: &str,
        store: &Store,
        p: [f64; 2],
        s: [f64; 2],
        shift: bool,
        zoom: f64,
    ) {
        self.sync(file_id, bytes, page, sheet, store, true);
        if self.cur_blocker.is_some() {
            self.message = self.blocker_text();
            return;
        }
        let tol = self.tol(zoom);
        if let Some(nk) = self.node_edit.clone() {
            let found = {
                let it = self.item(&nk).cloned();
                match it {
                    Some(it) => match self.obj_of(&it) {
                        Some(obj) => {
                            let pc = self.pages.get(&(file_id.to_string(), page));
                            pc.and_then(|pc| {
                                let r = if self.touch { 16.0 } else { 7.0 } / zoom;
                                nodes_of(pc, obj, &it.e).into_iter().find(|q| (q.x - p[0]).abs() <= r && (q.y - p[1]).abs() <= r)
                            })
                        }
                        None => None,
                    },
                    None => None,
                }
            };
            if let Some(node) = found {
                self.drag = Some(Drag::Node { key: nk, node, sx: s[0], sy: s[1], moved: false, live: None });
                return;
            }
            self.node_edit = None;
            self.message.clear();
        }
        if let Some(g) = self.style_key(p, zoom) {
            let sel = self.selected();
            if let Some(b) = box_of(&sel) {
                self.drag = Some(Drag::Scale { grip: g, box_: b, sx: s[0], sy: s[1], moved: false, t: None });
                return;
            }
        }
        let hit = hit_test(&self.cur_list, p, tol).map(|x| (x.key.clone(), x.kind));
        if let Some((key, _)) = hit {
            if shift {
                if let Some(i) = self.sel.iter().position(|k| k == &key) {
                    self.sel.remove(i);
                } else {
                    self.sel.push(key);
                }
                return;
            }
            let contains = self.sel.iter().any(|k| k == &key);
            if !contains {
                self.sel = vec![key];
            }
            self.drag = Some(Drag::Move { a: p, sx: s[0], sy: s[1], moved: false, t: None });
            return;
        }
        if !shift && !self.sel.is_empty() {
            self.sel.clear();
        }
        self.drag = Some(Drag::Window { a: p, b: p, sa: s, sb: s, moved: false, add: shift });
    }

    /// `move(p, sx, sy, e)` → true while a drag is in progress.
    #[allow(clippy::too_many_arguments)]
    pub fn mv(
        &mut self,
        file_id: &str,
        bytes: &[u8],
        page: usize,
        sheet: &str,
        store: &Store,
        p: [f64; 2],
        s: [f64; 2],
        shift: bool,
        zoom: f64,
    ) -> bool {
        self.sync(file_id, bytes, page, sheet, store, true);
        let Some(mut drag) = self.drag.take() else {
            return false;
        };
        let (sx0, sy0) = drag_start_s(&drag);
        let moved = drag_moved(&drag) || (s[0] - sx0).hypot(s[1] - sy0) > 3.0;
        set_moved(&mut drag, moved);
        if !moved {
            self.drag = Some(drag);
            return true;
        }
        match &mut drag {
            Drag::Move { a, t, .. } => {
                let mut dx = p[0] - a[0];
                let mut dy = p[1] - a[1];
                if shift {
                    if dx.abs() > dy.abs() {
                        dy = 0.0;
                    } else {
                        dx = 0.0;
                    }
                }
                *t = Some(translate(dx, dy));
            }
            Drag::Scale { grip, box_, t, .. } => {
                *t = Some(scale_for(*box_, grip, p, shift));
            }
            Drag::Window { b, sb, .. } => {
                *b = p;
                *sb = s;
            }
            Drag::Node { key, node, live, .. } => {
                let key = key.clone();
                let node = node.clone();
                let it = self.item(&key).cloned();
                if let Some(it) = it {
                    if let Some(obj) = self.obj_of(&it) {
                        if let Some(pc) = self.pages.get(&(file_id.to_string(), page)) {
                            *live = Some(move_node(pc, obj, &it.e, &node, p));
                        }
                    }
                }
            }
        }
        self.drag = Some(drag);
        let _ = zoom;
        true
    }

    /// `up(p, sx, sy)`.
    #[allow(clippy::too_many_arguments)]
    pub fn up(
        &mut self,
        file_id: &str,
        bytes: &[u8],
        page: usize,
        sheet: &str,
        store: &mut Store,
        p: [f64; 2],
        s: [f64; 2],
        shift: bool,
        zoom: f64,
    ) -> bool {
        self.sync(file_id, bytes, page, sheet, store, true);
        let Some(d) = self.drag.take() else {
            return false;
        };
        let _ = (p, s, shift, zoom);
        let keys = self.sel.clone();
        let st = self.list_state.clone();
        match d {
            Drag::Move { moved, t: Some(tm), .. } if moved && (tm[4] != 0.0 || tm[5] != 0.0) => {
                let label = t("base.undo.move", &[("n", Fill::N(keys.len() as f64))]);
                let next = with_move(Some(&st), &keys, &tm);
                self.commit(store, &label, &keys, next);
            }
            Drag::Scale { moved, t: Some(tm), .. } if moved => {
                let label = t("base.undo.scale", &[("n", Fill::N(keys.len() as f64))]);
                let next = with_move(Some(&st), &keys, &tm);
                self.commit(store, &label, &keys, next);
            }
            Drag::Node { key, moved: true, live: Some(live), .. } => {
                let next = with_nodes(Some(&st), &key, &live);
                self.commit(store, &t0("base.undo.points"), &[key], next);
            }
            Drag::Window { a, b, sa, sb, moved: true, add } => {
                let crossing = sb[0] < sa[0];
                let hits: Vec<String> =
                    in_rect(&self.cur_list, [a[0], a[1], b[0], b[1]], crossing).into_iter().map(|x| x.key.clone()).collect();
                if add {
                    for h in &hits {
                        if !self.sel.contains(h) {
                            self.sel.push(h.clone());
                        }
                    }
                } else {
                    self.sel = hits;
                }
                self.message =
                    if self.sel.is_empty() { t0("base.none") } else { t("base.selected", &[("n", Fill::N(self.sel.len() as f64))]) };
            }
            _ => {}
        }
        self.sync(file_id, bytes, page, sheet, store, true);
        true
    }

    /// `dblclick(p)`: a line of text selects and asks its words field for focus; anything else starts point editing.
    pub fn dblclick(&mut self, file_id: &str, bytes: &[u8], page: usize, sheet: &str, store: &Store, p: [f64; 2], zoom: f64) {
        self.sync(file_id, bytes, page, sheet, store, true);
        if self.cur_blocker.is_some() {
            return;
        }
        if let Some(hit) = hit_test(&self.cur_list, p, self.tol(zoom)) {
            let key = hit.key.clone();
            let kind = hit.kind;
            if kind == ShownKind::Text {
                self.sel = vec![key];
                self.focus_words = true;
            } else {
                self.start_points(&key);
            }
        }
    }

    /// `hover(p)`: the object under the pointer.
    pub fn hover(&mut self, file_id: &str, bytes: &[u8], page: usize, sheet: &str, store: &Store, p: [f64; 2], zoom: f64) {
        self.sync(file_id, bytes, page, sheet, store, true);
        if self.cur_blocker.is_some() {
            self.hover = None;
            return;
        }
        let key = if self.grip_at(p, zoom).is_some() { None } else { hit_test(&self.cur_list, p, self.tol(zoom)).map(|x| x.key.clone()) };
        self.hover = key;
    }

    // ---- keys ----

    /// Escape: a drag cancels, then point editing ends, then the selection clears.
    pub fn key_escape(&mut self) -> bool {
        if self.drag.is_some() {
            self.drag = None;
            return true;
        }
        if self.node_edit.is_some() {
            self.node_edit = None;
            self.message.clear();
            return true;
        }
        if !self.sel.is_empty() {
            self.sel.clear();
            return true;
        }
        false
    }

    /// Delete / Backspace: take the selection out of the page.
    pub fn delete(&mut self, store: &mut Store) -> bool {
        let keys = self.sel.clone();
        if keys.is_empty() {
            return false;
        }
        let st = self.list_state.clone();
        let label = t("base.undo.delete", &[("n", Fill::N(keys.len() as f64))]);
        let next = with_delete(Some(&st), &keys);
        if self.commit(store, &label, &keys, next) {
            self.sel.clear();
            self.node_edit = None;
            return true;
        }
        false
    }

    /// Enter: edit the points of the one selected shape.
    pub fn key_enter(&mut self) -> bool {
        if self.sel.len() != 1 {
            return false;
        }
        let key = self.sel[0].clone();
        self.start_points(&key);
        true
    }

    /// Ctrl+A: select every shown object.
    pub fn key_select_all(&mut self) -> bool {
        if self.cur_blocker.is_some() {
            return false;
        }
        self.sel = self.cur_list.iter().map(|x| x.key.clone()).collect();
        self.message = t("base.selected", &[("n", Fill::N(self.sel.len() as f64))]);
        true
    }

    /// Arrow keys: move the selection by a page-space delta (`step` = 1 px, Shift = 10 px).
    pub fn nudge(&mut self, store: &mut Store, dx: f64, dy: f64) -> bool {
        let keys = self.sel.clone();
        if keys.is_empty() {
            return false;
        }
        let st = self.list_state.clone();
        let label = t("base.undo.move", &[("n", Fill::N(keys.len() as f64))]);
        let next = with_move(Some(&st), &keys, &translate(dx, dy));
        self.commit(store, &label, &keys, next)
    }

    /// `startPoints(c, it)`.
    pub fn start_points(&mut self, key: &str) {
        let it = self.item(key).cloned();
        let Some(it) = it else { return };
        let ok = it.kind == ShownKind::Shape && it.added_index.is_none() && {
            match (self.obj_of(&it), self.pc()) {
                (Some(obj), Some(pc)) => !nodes_of(pc, obj, &it.e).is_empty(),
                _ => false,
            }
        };
        if !ok {
            self.message = t0("base.points.none");
            return;
        }
        self.sel = vec![key.to_string()];
        self.node_edit = Some(key.to_string());
        self.message = t0("base.points.hint");
    }

    // ---- changes from the Properties panel ----

    /// Put the selected objects' edits back as they were (the non-added ones).
    pub fn put_back(&mut self, store: &mut Store, keys: &[String]) {
        let mut next = self.list_state.clone();
        for k in keys {
            next.o.shift_remove(k);
        }
        let sheet = self.cur_sheet.clone();
        let label = t0("base.undo.reset");
        let v = next.to_json();
        if store
            .change(&label, |tx| {
                tx.set_base(&sheet, Some(&v));
                Ok::<(), StoreError>(())
            })
            .is_ok()
        {
            self.list_state = next;
            self.list_key = None;
        }
    }

    /// Put the whole sheet's content edits back (base.reset.sheet).
    pub fn reset_sheet(&mut self, store: &mut Store) {
        let sheet = self.cur_sheet.clone();
        let label = t0("base.undo.reset");
        if store
            .change(&label, |tx| {
                tx.set_base(&sheet, None);
                Ok::<(), StoreError>(())
            })
            .is_ok()
        {
            self.list_state = empty_base();
            self.list_key = None;
        }
        self.sel.clear();
        self.node_edit = None;
    }

    /// `wordsField` onchange: write a line of text's words in its own font; says what fell back to Helvetica.
    pub fn commit_words(&mut self, store: &mut Store, key: &str, v: &str) -> bool {
        let clean: String = v.chars().filter(|c| !(*c <= '\u{1f}' || *c == '\u{7f}')).collect();
        let now = {
            let it = self.item(key);
            match it {
                Some(it) => {
                    let obj_text = self.obj_of(it).map(|o| o.text.clone()).unwrap_or_default();
                    it.e.text.clone().unwrap_or(obj_text)
                }
                None => return false,
            }
        };
        if clean == now {
            return false;
        }
        let info = self.item(key).and_then(|it| self.obj_of(it)).and_then(|o| o.info.clone());
        let (missing, font) = match &info {
            Some(fi) => {
                let mut m = fi.encode(&clean).missing;
                m.sort();
                m.dedup();
                (m.into_iter().collect::<String>(), font_name(fi))
            }
            None => (String::new(), String::new()),
        };
        let label = t0("base.undo.words");
        if self.patch(store, &[key.to_string()], json!({ "text": clean }), label) {
            self.message = if missing.is_empty() {
                t0("base.text.done")
            } else {
                t("base.text.fallback", &[("letters", Fill::S(missing)), ("font", Fill::S(font))])
            };
            return true;
        }
        false
    }

    // ---- copy and paste of the page's own content (content-clip.js, 0.7.1 71.6) ----

    /// `copy()`: the selection as a content clip, or None (said why).
    #[allow(clippy::too_many_arguments)]
    pub fn copy_selected(
        &mut self,
        file_id: &str,
        bytes: &[u8],
        page: usize,
        sheet: &str,
        store: &Store,
        tab: &str,
        rotate: f64,
    ) -> Option<Value> {
        self.sync(file_id, bytes, page, sheet, store, true);
        if self.cur_blocker.is_some() {
            self.message = self.blocker_text();
            return None;
        }
        let items = self.selected();
        if items.is_empty() {
            self.message = t0("base.copy.need");
            return None;
        }
        let r = match self.pc() {
            Some(pc) => {
                let now = store.env.now_ms;
                cc_io_markup::base_edit::copy_content(bytes, page, pc, &self.list_state, &items, tab, sheet, rotate, now)
            }
            None => Err("empty".to_string()),
        };
        match r {
            Ok(c) => Some(c),
            Err(code) => {
                self.message = match code.as_str() {
                    "big" => t0("base.copy.big"),
                    "empty" => t0("base.copy.need"),
                    other => blocked_say(other, ""),
                };
                None
            }
        }
    }

    /// `remove()`: take the selection out (after a copy: cut).
    pub fn remove_selected(&mut self, store: &mut Store) -> bool {
        if self.cur_blocker.is_some() || self.sel.is_empty() {
            return false;
        }
        self.delete(store)
    }

    /// `paste(clip, how, {at, step, inView})`: draw a content clip into this page as one undo step; the paste is
    /// selected. how: `place` (where it was copied), `pointer` (centred at `at`), `offset` (a step down and right of
    /// where it was; at `at` when that is out of view).
    #[allow(clippy::too_many_arguments)]
    pub fn paste_content(
        &mut self,
        file_id: &str,
        bytes: &[u8],
        page: usize,
        sheet: &str,
        store: &mut Store,
        clip: &Value,
        how: &str,
        at: Option<[f64; 2]>,
        step: [f64; 2],
        in_view: &dyn Fn([f64; 2]) -> bool,
        rotate: f64,
    ) -> bool {
        self.sync(file_id, bytes, page, sheet, store, true);
        if self.cur_blocker.is_some() {
            self.message = self.blocker_text();
            return false;
        }
        let b: Option<[f64; 4]> = clip.get("box").and_then(Value::as_array).and_then(|a| {
            let v: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
            (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
        });
        let (mut delta, mut center) = (None, None);
        if how == "place" {
            delta = Some([0.0, 0.0]);
        } else if how == "pointer" && at.is_some() {
            center = at;
        } else {
            delta = Some(step);
            if let Some(b) = b {
                let mid = [(b[0] + b[2]) / 2.0 + step[0], (b[1] + b[3]) / 2.0 + step[1]];
                if !in_view(mid) && at.is_some() {
                    delta = None;
                    center = at;
                }
            }
        }
        self.paste_seq = self.paste_seq.saturating_add(1);
        let id = format!("p{}{}", cc_markup::js::radix36(cc_markup::js::f2u(store.env.now_ms)), self.paste_seq);
        let Some(item) = cc_markup::content_clip::paste_content(clip, Some(rotate), delta, center, &id) else {
            self.message = t0("base.refused.paste");
            return false;
        };
        let Some(add) = cc_io_markup::base_edit::clean_pasted(&item, self.list_state.add.len()) else {
            self.message = t0("base.refused.paste");
            return false;
        };
        let st = self.list_state.clone();
        let next = with_added(Some(&st), &[cc_io_markup::base_edit::Added::Pdf(add)]);
        let n = clip.get("n").and_then(Value::as_f64).unwrap_or(1.0);
        let label = t("base.undo.paste", &[("n", Fill::N(n))]);
        let v = next.to_json();
        let sheet_key = self.cur_sheet.clone();
        let r = store.change(&label, |tx| {
            tx.set_base(&sheet_key, Some(&v));
            Ok::<(), StoreError>(())
        });
        if r.is_err() {
            return false;
        }
        self.sel = vec![format!("a:{id}")];
        self.node_edit = None;
        self.list_state = next;
        self.list_key = None;
        true
    }

    /// The Properties panel's "Replace picture…": the selected picture's new picture (a checked PNG/JPEG data URL),
    /// one undo step.
    pub fn replace_picture(&mut self, store: &mut Store, key: &str, src: &str) -> bool {
        let st = self.list_state.clone();
        let next = with_picture(Some(&st), key, src);
        if self.commit(store, &t0("base.undo.picture"), &[key.to_string()], next) {
            self.message = t0("base.picture.done");
            true
        } else {
            false
        }
    }

    // ---- autosave: each page's edits by page index (base-ui.js `fileState` / `restore`) ----

    /// `fileState(f)`: every page's cleaned edits that are not empty, keyed by page index.
    pub fn file_state(&self, pages: &[(usize, String)], store: &Store) -> Value {
        let mut out = Map::new();
        for (i, key) in pages {
            let Some(v) = store.base.get(key) else { continue };
            let st = clean_base(v);
            if !is_empty_base(Some(&st)) {
                out.insert(i.to_string(), st.to_json());
            }
        }
        Value::Object(out)
    }

    /// `restore(f, saved)`: put saved edits back on the open pages (untrusted: `cleanBase`), as unsaved work. Returns
    /// how many pages got edits.
    pub fn restore(&mut self, pages: &[(usize, String)], store: &mut Store, saved: &Value) -> usize {
        let mut n = 0usize;
        for (i, key) in pages {
            let st = saved.get(i.to_string()).filter(|v| !v.is_null()).map(clean_base);
            let Some(st) = st else { continue };
            if is_empty_base(Some(&st)) {
                continue;
            }
            store.base.insert(key.clone(), st.to_json());
            store.dirty_sheets.insert(key.clone());
            n += 1;
        }
        if n > 0 {
            self.list_key = None;
        }
        n
    }

    // ---- overlay ----

    /// The overlay geometry for the current state (hover, selection, box and grips, points, window).
    pub fn overlay(&self, action: &str, sheet: &str, zoom: f64) -> BaseOverlay {
        let mut out = BaseOverlay::default();
        if self.cur_blocker.is_some() {
            return out;
        }
        let w = 1.5 / zoom;
        let sel_refs = self.selected();
        if let Some(hk) = self.hover.as_ref() {
            if self.drag.is_none() && !self.sel.contains(hk) {
                if let Some(it) = self.cur_list.iter().find(|x| &x.key == hk) {
                    out.hover = outline(&[it], &crate::markupprops::mix(action, sheet, 0.35), None, w);
                }
            }
        }
        let t: Option<Matrix> = match &self.drag {
            Some(Drag::Move { t, .. }) | Some(Drag::Scale { t, .. }) => *t,
            _ => None,
        };
        if !sel_refs.is_empty() {
            out.sel = outline(&sel_refs, action, t.as_ref(), w * 1.4);
        }
        if let Some(nk) = self.node_edit.as_ref() {
            if let Some(it) = self.cur_list.iter().find(|x| &x.key == nk) {
                let live = match &self.drag {
                    Some(Drag::Node { live: Some(l), .. }) => Some(l.clone()),
                    _ => None,
                };
                let mut e = it.e.clone();
                if let Some(l) = &live {
                    e.nodes = Some(l.clone());
                }
                if let (Some(obj), Some(pc)) = (self.obj_of(it), self.pc()) {
                    out.nodes = nodes_of(pc, obj, &e);
                    if live.is_some() {
                        out.live = Some(object_geom(pc, obj, &e));
                    }
                }
            }
        } else if !sel_refs.is_empty() {
            let mut b = box_of(&sel_refs);
            if let Some(bv) = b.as_mut() {
                if let Some(m) = t.as_ref() {
                    let a = apply(m, bv[0], bv[1]);
                    let z = apply(m, bv[2], bv[3]);
                    *bv = [a[0].min(z[0]), a[1].min(z[1]), a[0].max(z[0]), a[1].max(z[1])];
                }
                if self.drag.is_none() {
                    out.grips = grips_of(*bv);
                }
            }
            out.box_ = b;
        }
        if let Some(Drag::Window { sa, sb, moved: true, .. }) = &self.drag {
            out.window = Some((*sa, *sb));
        }
        out
    }

    // ---- Properties ----

    pub fn props_title(&self) -> String {
        if self.sel.is_empty() { t0("base.h") } else { t("base.h.sel", &[("n", Fill::N(self.sel.len() as f64))]) }
    }

    fn in_text(&self, it: &ShownItem) -> bool {
        self.obj_of(it).is_some_and(|o| o.in_text)
    }

    fn scan_note(&self) -> String {
        let mut has_image = false;
        let mut has_path = false;
        let mut has_text = false;
        if let Some(pc) = self.pc() {
            for o in &pc.objects {
                match o.kind {
                    ObjectKind::Image => has_image = true,
                    ObjectKind::Path => has_path = true,
                    ObjectKind::Text => has_text = true,
                    _ => {}
                }
            }
        }
        if has_image && !has_path && !has_text { t0("base.scan") } else { t0("base.empty") }
    }

    /// The Properties panel's body while the Content tool is on (base-ui.js `props`).
    pub fn props_ui(&mut self, ui: &mut egui::Ui, tok: &Tokens, store: &mut Store) {
        if self.cur_blocker.is_some() {
            note(ui, tok, &self.blocker_text());
            return;
        }
        if self.cur_sheet.is_empty() || self.pc().is_none() {
            note(ui, tok, &t0("props.empty"));
            return;
        }
        // what to pick
        ui.label(egui::RichText::new(t0("base.pick")).small().color(tok.text_dim));
        let mut kinds_changed = false;
        ui.horizontal_wrapped(|ui| {
            for k in KINDS.iter().copied() {
                let mut on = self.kinds.iter().any(|x| x == k);
                if ui.checkbox(&mut on, t0(&format!("base.kind.{k}"))).changed() {
                    let next: Vec<String> = KINDS
                        .iter()
                        .copied()
                        .filter(|&x| if x == k { on } else { self.kinds.iter().any(|y| y == x) })
                        .map(|x| x.to_string())
                        .collect();
                    if !next.is_empty() {
                        self.kinds = next;
                        kinds_changed = true;
                    }
                }
            }
        });
        if kinds_changed {
            let want = self.kinds.clone();
            let keep: Vec<String> =
                self.cur_list.iter().filter(|x| want.iter().any(|k| k == x.kind.as_str())).map(|x| x.key.clone()).collect();
            self.sel.retain(|k| keep.contains(k));
        }
        let sel: Vec<ShownItem> = self.selected().into_iter().cloned().collect();
        if !sel.is_empty() {
            let parts: Vec<String> = ["shape", "picture", "text", "pasted"]
                .iter()
                .filter_map(|k| {
                    let n = sel.iter().filter(|x| x.kind.as_str() == *k).count();
                    (n > 0).then(|| t(&format!("base.sel.{k}"), &[("n", Fill::N(n as f64))]))
                })
                .collect();
            note(ui, tok, &t("base.sel", &[("list", Fill::S(parts.join(", ")))]));
            let shapes: Vec<ShownItem> = sel.iter().filter(|x| x.kind == ShownKind::Shape && !self.in_text(x)).cloned().collect();
            if !shapes.is_empty() {
                let first = &shapes[0];
                let fo = self.obj_of(first);
                let stroke_now =
                    first.e.stroke.clone().or_else(|| fo.and_then(|o| o.stroke_rgb.clone())).unwrap_or_else(|| "#000000".to_string());
                let fill_now =
                    first.e.fill.clone().or_else(|| fo.and_then(|o| o.fill_rgb.clone())).unwrap_or_else(|| "#ffffff".to_string());
                let lw_now = first.e.lw.or_else(|| fo.map(|o| o.lw)).unwrap_or(1.0);
                let fills = shapes.iter().any(|x| x.fills);
                let keys: Vec<String> = shapes.iter().map(|x| x.key.clone()).collect();
                let label = Self::style_label(shapes.len());
                let mut set_stroke: Option<String> = None;
                let mut set_fill: Option<String> = None;
                let mut set_lw: Option<f64> = None;
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(t0("base.stroke")).small().color(tok.text_dim));
                    if let Some(v) = hex_draft(ui, &mut self.drafts, "stroke", &stroke_now) {
                        set_stroke = Some(v);
                    }
                });
                if fills {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(t0("base.fill")).small().color(tok.text_dim));
                        if let Some(v) = hex_draft(ui, &mut self.drafts, "fill", &fill_now) {
                            set_fill = Some(v);
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(t0("base.width")).small().color(tok.text_dim));
                    let sig = keys.join(",");
                    if self.lw_draft.as_ref().is_none_or(|(k, _)| k != &sig) {
                        self.lw_draft = Some((sig, lw_now));
                    }
                    if let Some((_, v)) = self.lw_draft.as_mut() {
                        let r = ui.add(egui::DragValue::new(v).range(0.0..=72.0).speed(0.25).max_decimals(2));
                        if (r.drag_stopped() || (r.changed() && !r.dragged())) && (*v - lw_now).abs() > 1e-9 && (0.0..=72.0).contains(v) {
                            set_lw = Some(*v);
                        }
                    }
                });
                if let Some(v) = set_stroke {
                    self.patch(store, &keys, json!({ "stroke": v }), label.clone());
                }
                if let Some(v) = set_fill {
                    self.patch(store, &keys, json!({ "fill": v }), label.clone());
                }
                if let Some(v) = set_lw {
                    self.patch(store, &keys, json!({ "lw": v }), label.clone());
                }
            }
            if sel.len() == 1 && sel[0].kind == ShownKind::Text {
                self.words_ui(ui, tok, store, &sel[0]);
            }
            let mut act: Option<u8> = None;
            ui.horizontal_wrapped(|ui| {
                if sel.len() == 1
                    && sel[0].kind == ShownKind::Picture
                    && ui.add(crate::shell::Btn::new(t0("base.picture.replace"))).on_hover_text(t0("base.picture.replace.title")).clicked()
                {
                    act = Some(4);
                }
                if sel.len() == 1
                    && sel[0].kind == ShownKind::Shape
                    && sel[0].added_index.is_none()
                    && ui.add(crate::shell::Btn::new(t0("base.points"))).on_hover_text(t0("base.points.title")).clicked()
                {
                    act = Some(1);
                }
                if sel.iter().any(|x| x.added_index.is_none() && !x.e.is_empty_edit())
                    && ui.add(crate::shell::Btn::new(t0("base.reset"))).clicked()
                {
                    act = Some(2);
                }
                if ui.add(crate::shell::Btn::new(t0("base.delete"))).clicked() {
                    act = Some(3);
                }
                if ui.add(crate::shell::Btn::new(t0("base.copy"))).on_hover_text(t0("base.copy.title")).clicked() {
                    act = Some(5);
                }
                if ui.add(crate::shell::Btn::new(t0("base.stamp"))).on_hover_text(t0("base.stamp.title")).clicked() {
                    act = Some(6);
                }
            });
            match act {
                Some(1) => self.start_points(&sel[0].key),
                Some(2) => {
                    let keys: Vec<String> = sel.iter().filter(|x| x.added_index.is_none()).map(|x| x.key.clone()).collect();
                    self.put_back(store, &keys);
                }
                Some(3) => {
                    self.delete(store);
                }
                Some(4) => {
                    self.ask_picture = Some(sel[0].key.clone());
                }
                Some(5) => {
                    self.want_copy = true;
                }
                Some(6) => {
                    self.want_stamp = true;
                }
                _ => {}
            }
        } else if self.cur_list.is_empty() {
            note(ui, tok, &self.scan_note());
        } else {
            note(ui, tok, &t0("base.hint"));
        }
        let n = self.list_state.o.len() + self.list_state.add.len();
        if n > 0 {
            note(ui, tok, &t("base.changes", &[("n", Fill::N(n as f64))]));
            if ui.add(crate::shell::Btn::new(t0("base.reset.sheet"))).clicked() {
                self.reset_sheet(store);
            }
        }
        note(ui, tok, &t0("base.note"));
    }

    /// `wordsField`: a line of text's words, in its own font; disabled with the reason when its font cannot be
    /// written here, and saying which letters print in Helvetica.
    fn words_ui(&mut self, ui: &mut egui::Ui, tok: &Tokens, store: &mut Store, it: &ShownItem) {
        let key = it.key.clone();
        let (info, obj_text) = match self.obj_of(it) {
            Some(o) => (o.info.clone(), o.text.clone()),
            None => (None, String::new()),
        };
        let now = it.e.text.clone().unwrap_or(obj_text);
        let why: Option<&'static str> = match &info {
            None => Some("font"),
            Some(fi) => {
                if fi.problem.as_deref() == Some("metrics") {
                    Some("metrics")
                } else if fi.problem.is_some() || fi.subtype == "Type3" {
                    Some("font")
                } else {
                    None
                }
            }
        };
        if self.words.as_ref().is_none_or(|(k, _)| k != &key) {
            self.words = Some((key.clone(), now.clone()));
        }
        let mut commit: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(t0("base.words")).small().color(tok.text_dim));
            if let Some((_, text)) = self.words.as_mut() {
                let r = ui.add_enabled(why.is_none(), egui::TextEdit::singleline(text).desired_width(180.0));
                if self.focus_words && why.is_none() {
                    r.request_focus();
                    self.focus_words = false;
                }
                if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    *text = now.clone();
                    r.surrender_focus();
                } else if r.lost_focus() && *text != now {
                    commit = Some(text.clone());
                }
            }
        });
        if let Some(v) = commit {
            self.commit_words(store, &key, &v);
        }
        match (&why, &info) {
            (Some(w), _) => note(ui, tok, &refusal(w)),
            (None, Some(fi)) => {
                let mut have: Vec<char> = fi.have().keys().copied().filter(|c| !c.is_whitespace()).collect();
                have.sort();
                have.dedup();
                let letters: String = have.into_iter().collect();
                let name = font_name(fi);
                let k = if fi.subset { "base.text.font.subset" } else { "base.text.font" };
                note(ui, tok, &t(k, &[("font", Fill::S(name)), ("letters", Fill::S(letters))]));
            }
            _ => {}
        }
    }
}

/// A `#rrggbb` field: commits on focus loss (Enter does that on a single-line field) when it reads as a colour; an
/// invalid value or Esc reverts to `value`.
fn hex_draft(ui: &mut egui::Ui, drafts: &mut HashMap<String, (String, String)>, id: &str, value: &str) -> Option<String> {
    let e = drafts.entry(id.to_string()).or_insert_with(|| (value.to_string(), value.to_string()));
    if e.0 != value {
        *e = (value.to_string(), value.to_string());
    }
    let r = ui.add(egui::TextEdit::singleline(&mut e.1).desired_width(84.0));
    if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        e.1 = value.to_string();
        r.surrender_focus();
        return None;
    }
    if r.lost_focus() {
        let v = e.1.trim().to_ascii_lowercase();
        let valid = v.starts_with('#') && v.len() == 7 && v.strip_prefix('#').is_some_and(|h| h.chars().all(|c| c.is_ascii_hexdigit()));
        if valid {
            if v != value {
                return Some(v);
            }
        } else {
            e.1 = value.to_string();
        }
    }
    None
}

fn hex_of(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn paint_outline(painter: &egui::Painter, at: &dyn Fn(f64, f64) -> egui::Pos2, it: &OutlineItem, zoom: f64) {
    for poly in cc_io_markup::base_edit::flatten_d(&it.d) {
        let pts: Vec<egui::Pos2> = poly.points.iter().map(|q| at(q[0], q[1])).collect();
        if pts.len() < 2 {
            continue;
        }
        if poly.closed
            && pts.len() >= 3
            && let Some(f) = it.fill.as_deref().and_then(|c| crate::pdfview::hex_color(c, it.falpha))
        {
            painter.add(egui::Shape::convex_polygon(pts.clone(), f, egui::Stroke::NONE));
        }
        if let Some(c) = crate::pdfview::hex_color(&it.stroke, it.alpha) {
            let mut line = pts;
            if poly.closed
                && let Some(first) = line.first().copied()
            {
                line.push(first);
            }
            let w = ((it.w * zoom) as f32).max(1.0);
            painter.add(egui::Shape::line(line, egui::Stroke::new(w, c)));
        }
    }
}

impl crate::pdfview::PdfView {
    pub(crate) fn base_args(&self) -> (String, std::sync::Arc<Vec<u8>>, usize, String) {
        (self.cur.id.clone(), std::sync::Arc::clone(&self.cur.bytes), self.page, self.sheet_key())
    }

    /// Keep the Content tool's view of the open sheet current, and rebuild the working copy when a sheet's edits
    /// changed (an edit, an undo or a redo).
    pub(crate) fn base_sync(&mut self) {
        let content = self.tools.tool == "content" && self.mode != "takeoff";
        let (file_id, bytes, page, key) = self.base_args();
        self.baseui.sync(&file_id, &bytes, page, &key, &self.store, content);
        self.base_rebuild();
    }

    /// `rebuild(f)`: the working copy from the original bytes + every sheet's edits; the view renders it and Save
    /// writes markups into it. No edits → the file as opened.
    pub(crate) fn base_rebuild(&mut self) {
        let mut states: Vec<(usize, cc_io_markup::base_edit::BaseState)> = Vec::new();
        for i in 0..self.cur.pages.len() {
            let key = self.cur.key_of(i);
            if let Some(v) = self.store.base.get(&key) {
                let st = clean_base(v);
                if !is_empty_base(Some(&st)) {
                    states.push((i, st));
                }
            }
        }
        if states == self.base_built {
            return;
        }
        self.base_built = states.clone();
        if states.is_empty() {
            self.cur.base_work = None;
            self.cur.base_doc = None;
            self.tex = None;
            return;
        }
        match cc_io_markup::base_edit::build_working(&self.cur.bytes, &states) {
            Ok(w) => {
                if let Some(b) = w.refused.first() {
                    self.baseui.message =
                        format!("{} {}", t("base.save.refused", &[("n", Fill::N(w.refused.len() as f64))]), refusal(&b.why));
                }
                match cc_io_takeoff::pdfread::open(&w.bytes) {
                    Ok(doc) => {
                        self.cur.base_doc = Some(doc);
                        self.cur.base_work = Some(w.bytes);
                        self.tex = None;
                    }
                    Err(e) => {
                        self.baseui.message = t("base.rebuild.failed", &[("error", Fill::S(e))]);
                    }
                }
            }
            Err(e) => {
                let code = e.code();
                let key = format!("base.blocked.{code}");
                let msg = t(&key, &[]);
                self.baseui.message = t("base.rebuild.failed", &[("error", Fill::S(msg))]);
            }
        }
    }

    /// The Content tool's pointer press (markupcraft.js pointer-ui.js: `ctx.baseUi.down`).
    pub(crate) fn base_down(&mut self, q: [f64; 2], s: [f64; 2], shift: bool, dbl: bool) {
        self.base_sync();
        let (file_id, bytes, page, key) = self.base_args();
        let zoom = self.zoom;
        self.baseui.down(&file_id, &bytes, page, &key, &self.store, q, s, shift, zoom);
        if dbl {
            self.baseui.dblclick(&file_id, &bytes, page, &key, &self.store, q, zoom);
        }
        self.base_sync();
    }

    /// The Content tool's pointer release.
    pub(crate) fn base_up(&mut self, q: [f64; 2], s: [f64; 2], shift: bool) {
        self.base_sync();
        let (file_id, bytes, page, key) = self.base_args();
        let zoom = self.zoom;
        self.baseui.up(&file_id, &bytes, page, &key, &mut self.store, q, s, shift, zoom);
        self.base_sync();
    }

    /// The Content tool's pointer move: a drag first, otherwise hover.
    pub(crate) fn base_move(&mut self, q: [f64; 2], s: [f64; 2], shift: bool) {
        let (file_id, bytes, page, key) = self.base_args();
        let zoom = self.zoom;
        if self.baseui.mv(&file_id, &bytes, page, &key, &self.store, q, s, shift, zoom) {
            return;
        }
        self.baseui.hover(&file_id, &bytes, page, &key, &self.store, q, zoom);
    }

    /// Esc with the Content tool: a drag cancels, then point editing ends, then the selection clears.
    pub(crate) fn base_key_escape(&mut self) {
        self.base_sync();
        self.baseui.key_escape();
        self.base_sync();
    }

    /// Enter with the Content tool: edit the one selected shape's points.
    pub(crate) fn base_key_enter(&mut self) {
        self.base_sync();
        self.baseui.key_enter();
        self.base_sync();
    }

    /// Delete / Backspace with the Content tool.
    pub(crate) fn base_key_delete(&mut self) {
        self.base_sync();
        self.baseui.delete(&mut self.store);
        self.base_sync();
    }

    /// Ctrl+A with the Content tool: every shown object.
    pub(crate) fn base_key_select_all(&mut self) {
        self.base_sync();
        self.baseui.key_select_all();
    }

    /// Arrow keys with the Content tool: `step` screen pixels (1, or 10 with Shift) in page space (the page's
    /// rotation and zoom taken into account).
    pub(crate) fn base_key_nudge(&mut self, dx_screen: f64, dy_screen: f64) {
        self.base_sync();
        let Some(info) = self.cur.pages.get(self.page) else { return };
        let tr = info.transform;
        let z = self.zoom;
        if z == 0.0 {
            return;
        }
        let a = cc_io_takeoff::pdfread::to_pdf(&tr, 0.0, 0.0);
        let b = cc_io_takeoff::pdfread::to_pdf(&tr, dx_screen / z, dy_screen / z);
        self.baseui.nudge(&mut self.store, b.0 - a.0, b.1 - a.1);
        self.base_sync();
    }

    /// The Content tool's Properties panel (props-ui.js: `ST.tool === 'content'` → `baseUi.props()`).
    pub(crate) fn base_props(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        self.base_sync();
        let title = self.baseui.props_title();
        crate::shell::h(ui, tok, &title);
        self.baseui.want_copy = false;
        self.baseui.want_stamp = false;
        self.baseui.ask_picture = None;
        self.baseui.props_ui(ui, tok, &mut self.store);
        // contentKinds kept in the settings between runs (`settings.contentKinds` → the tools' prefs)
        if self.tools.content_kinds.as_ref() != Some(&self.baseui.kinds) {
            self.tools.content_kinds = Some(self.baseui.kinds.clone());
            self.tools.prefs_dirty = true;
        }
        if let Some(key) = self.baseui.ask_picture.take() {
            self.base_pick_key = Some(key);
            self.want_pick = Some("base-picture");
        }
        if self.baseui.want_copy {
            self.content_copy("copy");
        }
        if self.baseui.want_stamp {
            self.base_sync();
            let (file_id, bytes, page, key) = self.base_args();
            let rot = self.page_rot();
            let clip = self.baseui.copy_selected(&file_id, &bytes, page, &key, &self.store, crate::markupedit::TAB, rot);
            if let Some(cc) = clip {
                self.dlg = Some(crate::markupedit::Dialog::StampName {
                    name: t0("stamp.save.name.content"),
                    content: Some(cc),
                    error: String::new(),
                });
            }
        }
        self.base_sync();
    }

    /// The clip's `at` (ISO time) as the JS compares it: the newer copy pastes.
    fn clip_at(v: &Value) -> &str {
        v.get("at").and_then(Value::as_str).unwrap_or("")
    }

    /// `hasClip()`: a markup clip, a page-content clip or a copied area (this window's or `AREA_KEY`) to paste.
    pub fn has_clip(&self) -> bool {
        self.clip.is_some() || self.content_clip.is_some() || self.current_area_clip().is_some()
    }

    /// `hasClip()` for copy / cut / duplicate: the Content tool's own selection or the markups'.
    pub fn has_copyable(&self) -> bool {
        if self.tools.tool == "content" {
            !self.baseui.sel.is_empty()
        } else if self.tools.tool == "areacopy" {
            self.areacopy.area.is_some()
        } else {
            !self.tools.sel.is_empty()
        }
    }

    /// `copyContentSel(verb)`: selected page content → the content clip (`ST.contentClip`); `cut` also takes it out.
    pub fn content_copy(&mut self, verb: &str) -> bool {
        self.base_sync();
        let (file_id, bytes, page, key) = self.base_args();
        let rot = self.page_rot();
        let Some(c) = self.baseui.copy_selected(&file_id, &bytes, page, &key, &self.store, crate::markupedit::TAB, rot) else {
            return false;
        };
        let n = c.get("n").and_then(Value::as_f64).unwrap_or(1.0);
        self.content_clip = Some(c);
        self.paste_run = (String::new(), 0);
        // this window keeps the clip in memory only (no browser storage here)
        self.baseui.message = t(&format!("base.{verb}.done.local"), &[("n", Fill::N(n))]);
        if verb == "cut" {
            self.base_sync();
            self.baseui.remove_selected(&mut self.store);
        }
        self.base_sync();
        true
    }

    /// `duplicate()` with the Content tool: a copy beside it; the clipboard is left as it was.
    pub fn content_duplicate(&mut self) {
        self.base_sync();
        let (file_id, bytes, page, key) = self.base_args();
        let rot = self.page_rot();
        let Some(cc) = self.baseui.copy_selected(&file_id, &bytes, page, &key, &self.store, crate::markupedit::TAB, rot) else {
            return;
        };
        let n = cc.get("n").and_then(Value::as_f64).unwrap_or(1.0);
        let step = self.screen_step(PASTE_STEP);
        if self.base_paste(&cc, "offset", None, step) {
            self.baseui.message = t("base.dup.done", &[("n", Fill::N(n))]);
        }
    }

    /// `baseUi.paste(clip, how, {at, step, inView})`: the clip drawn into this page as one undo step (no status line
    /// of its own; the caller says how it went).
    pub(crate) fn base_paste(&mut self, cc: &Value, how: &str, at: Option<[f64; 2]>, step: [f64; 2]) -> bool {
        self.base_sync();
        let (file_id, bytes, page, key) = self.base_args();
        let rot = self.page_rot();
        let sz = self.view_size;
        let tr = self.cur.pages.get(self.page).map_or([1.0, 0.0, 0.0, -1.0, 0.0, 0.0], |i| i.transform);
        let (zoom, pan) = (self.zoom, self.pan);
        let in_view = move |q: [f64; 2]| -> bool {
            let Some(sz) = sz else { return true };
            let (vx, vy) = pdfread::to_viewport(&tr, q[0], q[1]);
            let (x, y) = (vx * zoom + f64::from(pan.x), vy * zoom + f64::from(pan.y));
            x >= 0.0 && y >= 0.0 && x <= f64::from(sz.x) && y <= f64::from(sz.y)
        };
        let ok = self.baseui.paste_content(&file_id, &bytes, page, &key, &mut self.store, cc, how, at, step, &in_view, rot);
        self.base_sync();
        ok
    }

    /// `pasteContentClip(cc, how, pt)`: the Content tool comes on, the paste is drawn into the page and selected.
    pub fn paste_content_clip(&mut self, cc: &Value, how: &str, pt: Option<[f64; 2]>) -> bool {
        if self.mode == "takeoff" {
            return false;
        }
        let key = self.sheet_key();
        if self.tools.tool != "content" {
            self.tools.set_tool(&mut self.store, &key, "content");
        }
        self.base_sync();
        let src = cc.get("source").and_then(Value::as_str).unwrap_or("").to_string();
        let run = format!("{src}|{}|{key}", Self::clip_at(cc));
        let rn = if self.paste_run.0 == run { self.paste_run.1.saturating_add(1) } else { 1 };
        self.paste_run = (run, rn);
        let same = src == crate::markupedit::TAB && cc.get("sheet").and_then(Value::as_str) == Some(key.as_str());
        let steps = if how == "offset" { if same { f64::from(rn) } else { f64::from(rn) - 1.0 } } else { 0.0 };
        let step = self.screen_step(PASTE_STEP * steps);
        let at = match (how, pt) {
            ("pointer", Some(p)) => p,
            _ => self.view_center(),
        };
        let n = cc.get("n").and_then(Value::as_f64).unwrap_or(1.0);
        if self.base_paste(cc, how, Some(at), step) {
            let h = if how == "place" || how == "pointer" { how } else { "offset" };
            self.baseui.message = t(&format!("base.paste.done.{h}"), &[("n", Fill::N(n))]);
            true
        } else {
            false
        }
    }

    /// The picture picked for "Replace picture…" (`pickPicture`): a PNG or JPEG becomes the picture's new picture;
    /// anything else says why not.
    pub fn base_set_picture(&mut self, file: &str, bytes: &[u8]) {
        self.base_sync();
        let key = self.base_pick_key.take();
        let lower = file.to_ascii_lowercase();
        let ok_name = [".png", ".jpg", ".jpeg"].iter().any(|e| lower.ends_with(e));
        let src = if ok_name { cc_io_markup::picture::picture_from(bytes).unwrap_or_default() } else { String::new() };
        if src.is_empty() {
            self.baseui.message = t0("base.picture.bad");
            self.base_sync();
            return;
        }
        let Some(key) = key else { return };
        self.baseui.replace_picture(&mut self.store, &key, &src);
        self.base_sync();
    }

    // ---- markups into the page (`intoPage` / `putIntoPage`, props-ui.js) ----

    /// `intoPage(list)`: markups that can become the page's own line work (None when none of them can).
    pub(crate) fn page_added_items(&self, list: &[Markup]) -> Option<Vec<cc_io_markup::base_edit::Added>> {
        let key = self.sheet_key();
        if list.is_empty() || list.iter().any(|m| m.sheet() != key || m.locked) {
            return None;
        }
        let stamp = cc_markup::js::radix36(cc_markup::js::f2u(self.store.env.now_ms));
        let mut k = 0usize;
        let mut items = Vec::new();
        for m in list {
            let env = self.env_of(m);
            let disp = cc_markup::geom::display_of(m, &env).list;
            let got = cc_io_markup::base_edit::content_from_list(&disp, "#ffffff", &mut |_| {
                let id = format!("m{stamp}-{k}");
                k += 1;
                id
            })?;
            items.extend(got);
        }
        Some(items)
    }

    /// Whether these markups can go into the page (the Properties panel's "Put into the page" button shows then).
    pub fn can_into_page(&self, list: &[Markup]) -> bool {
        self.page_added_items(list).is_some()
    }

    /// `putIntoPage(list)`: opaque line work becomes the page's own content, one undo step (the markups go).
    pub fn put_into_page(&mut self, list: &[Markup]) -> bool {
        let key = self.sheet_key();
        let Some(items) = self.page_added_items(list) else {
            self.tools.message = t0("base.into.cant");
            return false;
        };
        self.base_sync();
        if self.baseui.cur_blocker().is_some() {
            self.baseui.message = self.baseui.blocker_text();
            return false;
        }
        let st = self.store.base.get(&key).map(clean_base).unwrap_or_default();
        let next = with_added(Some(&st), &items);
        let label = t("base.undo.into", &[("n", Fill::N(list.len() as f64))]);
        let v = next.to_json();
        let sheet = key.clone();
        let r = self.store.change(&label, |tx| {
            for m in list {
                tx.remove(&m.id);
            }
            tx.set_base(&sheet, Some(&v));
            Ok::<(), StoreError>(())
        });
        if r.is_err() {
            return false;
        }
        self.baseui.message = t("base.into.done", &[("n", Fill::N(list.len() as f64))]);
        self.base_sync();
        true
    }

    // ---- autosave (base-ui.js `fileState` / `restore`) ----

    /// `baseUi.fileState(f)`: this file's pages' content edits, by page index.
    pub fn base_file_state(&self) -> Value {
        let pages: Vec<(usize, String)> = (0..self.cur.pages.len()).map(|i| (i, self.cur.key_of(i))).collect();
        self.baseui.file_state(&pages, &self.store)
    }

    /// `baseUi.restore(f, st.base)`: put saved content edits back on this file's open pages as unsaved work.
    pub fn base_restore(&mut self, saved: &Value) -> usize {
        let pages: Vec<(usize, String)> = (0..self.cur.pages.len()).map(|i| (i, self.cur.key_of(i))).collect();
        let n = self.baseui.restore(&pages, &mut self.store, saved);
        if n > 0 {
            self.base_rebuild();
            self.base_sync();
        }
        n
    }

    /// Draw the page-content tool's overlay: hover and selection outlines, the box and its grips, the points being
    /// edited, and the selection window.
    pub(crate) fn draw_base(&self, painter: &egui::Painter, origin: egui::Pos2, tok: &Tokens) {
        let Some(info) = self.cur.pages.get(self.page) else { return };
        let tr = info.transform;
        let z = self.zoom;
        let at = |x: f64, y: f64| {
            let (vx, vy) = cc_io_takeoff::pdfread::to_viewport(&tr, x, y);
            origin + egui::Vec2::new((vx * z) as f32, (vy * z) as f32)
        };
        let action = hex_of(tok.accent);
        let sheet = hex_of(tok.sheet);
        let ov = self.baseui.overlay(&action, &sheet, z);
        let stroke_c = crate::pdfview::hex_color(&action, 1.0).unwrap_or(tok.accent);
        let sheet_c = crate::pdfview::hex_color(&sheet, 1.0).unwrap_or(tok.sheet);
        for it in ov.hover.iter().chain(ov.sel.iter()) {
            paint_outline(painter, &at, it, z);
        }
        if let Some(d) = &ov.live {
            let item = OutlineItem { d: d.clone(), stroke: action.clone(), w: 1.5 / z * 1.4, alpha: 1.0, fill: None, falpha: 0.0 };
            paint_outline(painter, &at, &item, z);
        }
        if let Some(b) = ov.box_ {
            let c = [at(b[0], b[1]), at(b[2], b[1]), at(b[2], b[3]), at(b[0], b[3])];
            painter.add(egui::Shape::closed_line(c.to_vec(), egui::Stroke::new(1.0, stroke_c)));
            for g in &ov.grips {
                let q = at(g.x, g.y);
                let half = if self.baseui.touch { 7.0 } else { 4.5 };
                let r = egui::Rect::from_center_size(q, egui::Vec2::splat(half * 2.0));
                painter.rect_filled(r, 0.0, sheet_c);
                painter.rect_stroke(r, 0.0, egui::Stroke::new(1.5, stroke_c), egui::StrokeKind::Inside);
            }
        }
        for n in &ov.nodes {
            let q = at(n.x, n.y);
            if n.kind == NodeKind::Handle {
                if let Some(to) = n.to {
                    painter.line_segment([at(to[0], to[1]), q], egui::Stroke::new(1.0, stroke_c));
                }
                painter.circle_filled(q, 3.5, sheet_c);
                painter.circle_stroke(q, 3.5, egui::Stroke::new(1.0, stroke_c));
            } else {
                let r = egui::Rect::from_center_size(q, egui::Vec2::splat(8.0));
                painter.rect_filled(r, 0.0, sheet_c);
                painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, stroke_c), egui::StrokeKind::Inside);
            }
        }
        if let Some((a, b)) = ov.window {
            let o = origin;
            let r = egui::Rect::from_two_pos(o + egui::Vec2::new(a[0] as f32, a[1] as f32), o + egui::Vec2::new(b[0] as f32, b[1] as f32));
            let crossing = b[0] < a[0];
            let c = if crossing { tok.layers[2] } else { tok.accent };
            painter.rect_filled(r, 0.0, c.gamma_multiply(0.12));
            painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, c), egui::StrokeKind::Inside);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/markupcraft/io-markup/tests/data/base-content-1.pdf"))
            .expect("base-content-1.pdf")
    }

    fn setup_named(name: &str) -> (Vec<u8>, Store, BaseUi) {
        let bytes = std::fs::read(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/markupcraft/io-markup/tests/data").join(name),
        )
        .expect("fixture");
        let store = Store::new();
        let mut ui = BaseUi::default();
        ui.sync("f1", &bytes, 0, "f1:0", &store, true);
        (bytes, store, ui)
    }

    fn setup() -> (Vec<u8>, Store, BaseUi) {
        setup_named("base-content-1.pdf")
    }

    fn loose(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    fn base_o(store: &Store) -> Option<&Value> {
        store.base.get("f1:0").and_then(|v| v.get("o"))
    }

    #[test]
    fn grips_and_scale() {
        let g = grips_of([0.0, 0.0, 100.0, 50.0]);
        assert_eq!(g.len(), 8);
        let at = |k: &str| g.iter().find(|x| x.key == k).map(|x| (x.x, x.y)).unwrap();
        assert_eq!(at("nw"), (0.0, 50.0));
        assert_eq!(at("n"), (50.0, 50.0));
        assert_eq!(at("ne"), (100.0, 50.0));
        assert_eq!(at("e"), (100.0, 25.0));
        assert_eq!(at("se"), (100.0, 0.0));
        assert_eq!(at("s"), (50.0, 0.0));
        assert_eq!(at("sw"), (0.0, 0.0));
        assert_eq!(at("w"), (0.0, 25.0));
        let se = *g.iter().find(|x| x.key == "se").unwrap();
        let t = scale_for([0.0, 0.0, 100.0, 50.0], &se, [200.0, 0.0], false);
        assert_eq!(t, [2.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let tk = scale_for([0.0, 0.0, 100.0, 50.0], &se, [200.0, 0.0], true);
        assert_eq!(tk, [2.0, 0.0, 0.0, 2.0, 0.0, -50.0]);
    }

    #[test]
    fn shown_objects_and_click_select() {
        let (bytes, store, mut ui) = setup();
        assert_eq!(ui.cur_blocker, None);
        assert!(ui.cur_list.iter().any(|x| x.key == "26" && x.kind == ShownKind::Shape));
        assert!(ui.cur_list.iter().any(|x| x.key == "33" && x.kind == ShownKind::Text));
        assert!(ui.cur_list.iter().any(|x| x.key == "52" && x.kind == ShownKind::Picture));
        // click the big shape, then Shift-click the text
        ui.down("f1", &bytes, 0, "f1:0", &store, [50.0, 50.0], [50.0, 50.0], false, 1.0);
        ui.up("f1", &bytes, 0, "f1:0", &mut Store::new(), [50.0, 50.0], [50.0, 50.0], false, 1.0);
        assert!(ui.sel.contains(&"26".to_string()), "sel={:?}", ui.sel);
        ui.down("f1", &bytes, 0, "f1:0", &store, [100.0, 84.0], [100.0, 84.0], true, 1.0);
        assert!(ui.sel.contains(&"33".to_string()));
        assert!(ui.sel.contains(&"26".to_string()));
        // Shift-click again takes it out
        ui.down("f1", &bytes, 0, "f1:0", &store, [100.0, 84.0], [100.0, 84.0], true, 1.0);
        assert!(!ui.sel.contains(&"33".to_string()));
        // kinds filter: shapes only
        ui.select(vec!["33".into(), "26".into()]);
        ui.kinds = vec!["shape".into()];
        ui.sync("f1", &bytes, 0, "f1:0", &store, true);
        assert!(!ui.cur_list.iter().any(|x| x.kind == ShownKind::Text));
    }

    #[test]
    fn box_select_window_and_crossing() {
        let (bytes, store, mut ui) = setup();
        // a crossing window from empty space takes the text 43 and the full-page shape 26
        ui.down("f1", &bytes, 0, "f1:0", &store, [150.0, 30.0], [150.0, 30.0], false, 1.0);
        assert!(ui.drag.is_some());
        ui.mv("f1", &bytes, 0, "f1:0", &store, [15.0, 10.0], [15.0, 10.0], false, 1.0);
        ui.up("f1", &bytes, 0, "f1:0", &mut Store::new(), [15.0, 10.0], [15.0, 10.0], false, 1.0);
        assert!(ui.sel.contains(&"43".to_string()), "sel={:?}", ui.sel);
        assert!(ui.sel.contains(&"26".to_string()));
        assert_eq!(ui.message, t("base.selected", &[("n", Fill::N(ui.sel.len() as f64))]));
        // a window over empty space selects nothing
        ui.down("f1", &bytes, 0, "f1:0", &store, [150.0, 200.0], [150.0, 200.0], false, 1.0);
        ui.mv("f1", &bytes, 0, "f1:0", &store, [300.0, 300.0], [300.0, 300.0], false, 1.0);
        ui.up("f1", &bytes, 0, "f1:0", &mut Store::new(), [300.0, 300.0], [300.0, 300.0], false, 1.0);
        assert!(ui.sel.is_empty());
        assert_eq!(ui.message, t0("base.none"));
    }

    #[test]
    fn move_undo_and_reset() {
        let (bytes, mut store, mut ui) = setup();
        ui.select(vec!["33".into()]);
        // drag the text 10 pt right
        ui.down("f1", &bytes, 0, "f1:0", &store, [100.0, 84.0], [100.0, 84.0], false, 1.0);
        ui.mv("f1", &bytes, 0, "f1:0", &store, [110.0, 84.0], [110.0, 84.0], false, 1.0);
        ui.up("f1", &bytes, 0, "f1:0", &mut store, [110.0, 84.0], [110.0, 84.0], false, 1.0);
        let tm = base_o(&store).and_then(|o| o.get("33")).and_then(|e| e.get("T")).cloned().expect("T written");
        assert_eq!(tm, json!([1.0, 0.0, 0.0, 1.0, 10.0, 0.0]));
        assert_eq!(store.undo_stack.last().map(|s| s.label.clone()), Some(t("base.undo.move", &[("n", Fill::N(1.0))])));
        assert_eq!(store.undo(), Some(t("base.undo.move", &[("n", Fill::N(1.0))])));
        assert!(store.base.is_empty());
        store.redo();
        assert!(base_o(&store).is_some());
        // put back the single object's edits
        ui.sync("f1", &bytes, 0, "f1:0", &store, true);
        ui.put_back(&mut store, &["33".to_string()]);
        assert!(store.base.get("f1:0").is_none(), "the empty state is removed");
        // arrow nudge by 5 pt
        ui.select(vec!["33".into()]);
        assert!(ui.nudge(&mut store, 5.0, 0.0));
        let tm = base_o(&store).and_then(|o| o.get("33")).and_then(|e| e.get("T")).cloned().expect("T written");
        assert_eq!(tm, json!([1.0, 0.0, 0.0, 1.0, 5.0, 0.0]));
    }

    #[test]
    fn resize_by_grip() {
        let (bytes, mut store, mut ui) = setup();
        ui.select(vec!["33".into()]);
        // the text's box is [72, 77.4, 134, 90.8]: drag its south-east grip (134, 77.4) to x = 144
        ui.down("f1", &bytes, 0, "f1:0", &store, [134.0, 77.4], [134.0, 77.4], false, 1.0);
        assert!(matches!(ui.drag, Some(Drag::Scale { grip, .. }) if grip.key == "se"));
        ui.mv("f1", &bytes, 0, "f1:0", &store, [144.0, 77.4], [144.0, 77.4], false, 1.0);
        ui.up("f1", &bytes, 0, "f1:0", &mut store, [144.0, 77.4], [144.0, 77.4], false, 1.0);
        let tm: Vec<f64> =
            serde_json::from_value(base_o(&store).and_then(|o| o.get("33")).and_then(|e| e.get("T")).cloned().expect("T written")).unwrap();
        assert_eq!(tm.len(), 6);
        // the grip scales about the opposite side (x0 = 72, y1 = 90.8)
        let sx = (144.0 - 72.0) / (134.004 - 72.0);
        let sy = (77.4 - 90.8) / (77.36 - 90.8);
        assert!(loose(tm[0], sx), "sx={} want {sx}", tm[0]);
        assert!(loose(tm[3], sy), "sy={} want {sy}", tm[3]);
        assert!(loose(tm[4], 72.0 - 72.0 * sx), "tx={}", tm[4]);
        assert!(loose(tm[5], 90.8 - 90.8 * sy), "ty={}", tm[5]);
        assert_eq!(store.undo_stack.last().map(|s| s.label.clone()), Some(t("base.undo.scale", &[("n", Fill::N(1.0))])));
    }

    #[test]
    fn delete_refuses_gone_and_restores() {
        let (bytes, mut store, mut ui) = setup();
        ui.select(vec!["35".into()]);
        assert!(ui.delete(&mut store));
        assert_eq!(base_o(&store).and_then(|o| o.get("35")).and_then(|e| e.get("del")), Some(&json!(true)));
        ui.sync("f1", &bytes, 0, "f1:0", &store, true);
        assert!(!ui.cur_list.iter().any(|x| x.key == "35"));
        // a dry run on an object that is not on the page says so
        assert_eq!(ui.trial(&["no-such-key".into()], &BaseState::default()), Some("gone".to_string()));
        // undo brings it back
        store.undo();
        ui.sync("f1", &bytes, 0, "f1:0", &store, true);
        assert!(ui.cur_list.iter().any(|x| x.key == "35"));
    }

    #[test]
    fn edit_points_and_move_one() {
        let (bytes, mut store, mut ui) = setup_named("base-edit-curve.pdf");
        let doc = LibDoc::parse(&bytes).unwrap();
        let pc = read_page(&doc, 0).unwrap();
        let obj = pc.by_key.get("4").and_then(|i| pc.objects.get(*i)).cloned().expect("object 4");
        let nodes = nodes_of(&pc, &obj, &cc_io_markup::base_edit::BaseEdit::default());
        assert!(!nodes.is_empty());
        ui.select(vec!["4".into()]);
        assert!(ui.key_enter());
        assert_eq!(ui.node_edit.as_deref(), Some("4"));
        assert_eq!(ui.message, t0("base.points.hint"));
        let n = nodes[0].clone();
        ui.down("f1", &bytes, 0, "f1:0", &store, [n.x, n.y], [n.x, n.y], false, 1.0);
        assert!(matches!(ui.drag, Some(Drag::Node { key: ref k, .. }) if k == "4"));
        ui.mv("f1", &bytes, 0, "f1:0", &store, [n.x + 1.0, n.y], [n.x + 5.0, n.y], false, 1.0);
        ui.up("f1", &bytes, 0, "f1:0", &mut store, [n.x + 1.0, n.y], [n.x + 5.0, n.y], false, 1.0);
        let nodes_saved = base_o(&store).and_then(|o| o.get("4")).and_then(|e| e.get("nodes")).cloned().expect("nodes written");
        assert!(nodes_saved.as_object().is_some_and(|m| !m.is_empty()));
        assert_eq!(store.undo_stack.last().map(|s| s.label.clone()), Some(t0("base.undo.points")));
        // Esc ends point editing
        ui.key_escape();
        assert!(ui.node_edit.is_none());
        // a shape with no points says so instead of entering point editing
        let (_bytes2, _store2, mut ui2) = setup();
        ui2.select(vec!["26".into()]);
        ui2.key_enter();
        assert!(ui2.node_edit.is_none());
        assert_eq!(ui2.message, t0("base.points.none"));
    }

    #[test]
    fn words_written_in_the_line_s_own_font() {
        let (bytes, mut store, mut ui) = setup();
        ui.select(vec!["33".into()]);
        assert!(ui.commit_words(&mut store, "33", "Hi"));
        assert_eq!(base_o(&store).and_then(|o| o.get("33")).and_then(|e| e.get("text")), Some(&json!("Hi")));
        assert_eq!(ui.message, t0("base.text.done"));
        assert_eq!(store.undo(), Some(t0("base.undo.words")));
        assert!(store.base.is_empty());
        // an unchanged value writes nothing; control characters are dropped before writing
        ui.sync("f1", &bytes, 0, "f1:0", &store, true);
        ui.select(vec!["33".into()]);
        let now = ui
            .item("33")
            .map(|x| x.e.text.clone().or_else(|| ui.obj_of(x).map(|o| o.text.clone())).unwrap_or_default())
            .unwrap_or_default();
        assert!(!ui.commit_words(&mut store, "33", &now));
        assert!(ui.commit_words(&mut store, "33", &format!("{now}\u{7}!")));
        let written = base_o(&store).and_then(|o| o.get("33")).and_then(|e| e.get("text")).and_then(Value::as_str).unwrap_or("");
        assert_eq!(written, format!("{now}!"));
        assert!(!written.chars().any(|c| c == '\u{7}'));
    }

    #[test]
    fn overlay_geometry() {
        let (bytes, store, mut ui) = setup();
        ui.select(vec!["33".into()]);
        ui.sync("f1", &bytes, 0, "f1:0", &store, true);
        let ov = ui.overlay("#d0021b", "#ffffff", 1.0);
        assert_eq!(ov.sel.len(), 1);
        let b = ov.box_.expect("selection box");
        assert!(
            (b[0] - 72.0).abs() < 0.01 && (b[1] - 77.36).abs() < 0.01 && (b[2] - 134.004).abs() < 0.01 && (b[3] - 90.8).abs() < 0.01,
            "box={b:?}"
        );
        assert_eq!(ov.grips.len(), 8);
        // hidden while a drag is in progress
        ui.down("f1", &bytes, 0, "f1:0", &store, [100.0, 84.0], [100.0, 84.0], false, 1.0);
        let ov = ui.overlay("#d0021b", "#ffffff", 1.0);
        assert!(ov.grips.is_empty());
    }

    fn png_url() -> String {
        let url = cc_io_markup::picture::signature_png(&[vec![[10.0, 10.0], [30.0, 40.0]]]).expect("a png");
        cc_io_markup::picture::picture_from(&cc_markup::imagestamp::b64_decode(url.split_once(";base64,").unwrap().1)).expect("a data url")
    }

    fn view_with_content_tool() -> crate::pdfview::PdfView {
        let bytes = fixture();
        let mut v = crate::pdfview::PdfView::open("base.pdf", &bytes).expect("opens");
        let key = v.sheet_key();
        v.tools.set_tool(&mut v.store, &key, "content");
        v.base_sync();
        v
    }

    #[test]
    fn content_copy_paste_duplicate_cut_and_replace_picture() {
        let (bytes, mut store, mut ui) = setup();
        let shape = ui.cur_list.iter().find(|x| x.kind == ShownKind::Shape).expect("a shape").key.clone();
        ui.select(vec![shape.clone()]);
        let clip = ui.copy_selected("f1", &bytes, 0, "f1:0", &store, "tab-1", 0.0).expect("a content clip");
        assert_eq!(clip["format"], json!("markupcraft-content-clip"));
        assert_eq!(clip["n"], json!(1));
        assert_eq!(clip["kinds"], json!({"shape": 1}));
        assert_eq!(clip["source"], json!("tab-1"));
        assert_eq!(clip["sheet"], json!("f1:0"));
        // with nothing selected it says what to do
        ui.select(vec![]);
        assert!(ui.copy_selected("f1", &bytes, 0, "f1:0", &store, "tab-1", 0.0).is_none());
        assert_eq!(ui.message, t0("base.copy.need"));
        // paste in place: one `add` item of kind pdf, the paste selected, one undo step
        ui.select(vec![shape.clone()]);
        assert!(ui.paste_content("f1", &bytes, 0, "f1:0", &mut store, &clip, "place", None, [0.0, 0.0], &|_| true, 0.0));
        let add_of = |store: &Store| -> Vec<Value> {
            store.base.get("f1:0").and_then(|v| v.get("add")).and_then(Value::as_array).cloned().unwrap_or_default()
        };
        let adds = add_of(&store);
        assert_eq!(adds.len(), 1);
        assert_eq!(adds[0]["kind"], json!("pdf"));
        assert_eq!(ui.sel.len(), 1);
        assert!(ui.sel[0].starts_with("a:"));
        assert_eq!(store.undo_stack.last().map(|s| s.label.clone()), Some(t("base.undo.paste", &[("n", Fill::N(1.0))])));
        // a step down and right moves the pasted content (the paste matrix carries the step)
        assert!(ui.paste_content(
            "f1",
            &bytes,
            0,
            "f1:0",
            &mut store,
            &clip,
            "offset",
            Some([9999.0, 9999.0]),
            [10.0, -5.0],
            &|_| true,
            0.0
        ));
        let adds = add_of(&store);
        assert_eq!(adds.len(), 2);
        let t2: Vec<f64> = adds[1]["T"].as_array().unwrap().iter().filter_map(Value::as_f64).collect();
        assert!((t2[4] - 10.0).abs() < 1e-9 && (t2[5] + 5.0).abs() < 1e-9, "T={t2:?}");
        // off screen with a point: centred there instead of the step
        assert!(ui.paste_content(
            "f1",
            &bytes,
            0,
            "f1:0",
            &mut store,
            &clip,
            "offset",
            Some([200.0, 300.0]),
            [10.0, 10.0],
            &|_| false,
            0.0
        ));
        let adds = add_of(&store);
        assert_eq!(adds.len(), 3);
        let t3: Vec<f64> = adds[2]["T"].as_array().unwrap().iter().filter_map(Value::as_f64).collect();
        assert!(t3[4].abs() > 1.0 || t3[5].abs() > 1.0);
        // undo walks back the pastes
        store.undo();
        assert_eq!(add_of(&store).len(), 2);
        // put the selection back with remove (what cut does): the shape is marked deleted
        ui.select(vec![shape.clone()]);
        assert!(ui.remove_selected(&mut store));
        assert_eq!(base_o(&store).and_then(|o| o.get(&shape)).and_then(|e| e.get("del")), Some(&json!(true)));
        // replace picture: a picked PNG becomes the picture's new picture
        let pic = ui.cur_list.iter().find(|x| x.kind == ShownKind::Picture).expect("a picture").key.clone();
        ui.select(vec![pic.clone()]);
        let src = png_url();
        assert!(ui.replace_picture(&mut store, &pic, &src));
        assert_eq!(ui.message, t0("base.picture.done"));
        assert_eq!(base_o(&store).and_then(|o| o.get(&pic)).and_then(|e| e.get("img")), Some(&json!(src)));
        assert_eq!(store.undo_stack.last().map(|s| s.label.clone()), Some(t0("base.undo.picture")));
    }

    #[test]
    fn touch_widens_the_tolerances() {
        let (bytes, store, mut ui) = setup();
        // the shape with the largest box, so a point 8 px off a corner is 8 px off every grip
        let item = ui
            .cur_list
            .iter()
            .filter(|x| x.kind == ShownKind::Shape)
            .max_by(|a, b| {
                let area = |x: &ShownItem| (x.box_[2] - x.box_[0]) * (x.box_[3] - x.box_[1]);
                area(a).partial_cmp(&area(b)).unwrap_or(std::cmp::Ordering::Equal)
            })
            .expect("a shape")
            .clone();
        ui.select(vec![item.key.clone()]);
        ui.sync("f1", &bytes, 0, "f1:0", &store, true);
        let b = box_of(&[&item]).expect("a box");
        let grips = grips_of(b);
        let g = grips[0]; // nw at (x0, y1)
        let p = [g.x - 8.0, g.y + 8.0];
        assert!(grips.iter().all(|q| (q.x - p[0]).hypot(q.y - p[1]) > 8.0), "box {b:?}");
        // a mouse misses a grip 8*sqrt(2) px away; a finger (touch) catches it
        ui.touch = false;
        assert!(ui.grip_at(p, 1.0).is_none());
        ui.touch = true;
        assert!(ui.grip_at(p, 1.0).is_some());
        assert_eq!(ui.tol(1.0), 14.0);
        ui.touch = false;
        assert_eq!(ui.tol(1.0), 5.0);
    }

    #[test]
    fn content_tool_ui_copy_paste_duplicate_cut_and_stamp() {
        let mut v = view_with_content_tool();
        let key = v.sheet_key();
        let shape = v.baseui.cur_list.iter().find(|x| x.kind == ShownKind::Shape).expect("a shape").key.clone();
        v.baseui.select(vec![shape.clone()]);
        assert!(v.content_copy("copy"));
        let clip = v.content_clip.clone().expect("the content clip");
        let n = clip["n"].as_f64().unwrap_or(1.0);
        assert_eq!(v.baseui.message, t("base.copy.done.local", &[("n", Fill::N(n))]));
        let add_n = |v: &crate::pdfview::PdfView| -> usize {
            v.store.base.get(&key).and_then(|x| x.get("add")).and_then(Value::as_array).map_or(0, Vec::len)
        };
        // duplicate: a copy beside it; the clipboard is left alone
        v.content_duplicate();
        assert_eq!(add_n(&v), 1);
        assert_eq!(v.baseui.message, t("base.dup.done", &[("n", Fill::N(n))]));
        assert_eq!(v.content_clip.as_ref().map(|c| c["at"].clone()), Some(clip["at"].clone()));
        // paste in place (through paste(), which picks the newer clip): a second item, the Content tool stays on
        v.paste("place", None);
        assert_eq!(add_n(&v), 2);
        assert_eq!(v.tools.tool, "content");
        assert_eq!(v.baseui.message, t("base.paste.done.place", &[("n", Fill::N(n))]));
        // paste at the pointer: centred there
        v.paste("pointer", Some([123.0, 234.0]));
        assert_eq!(add_n(&v), 3);
        assert_eq!(v.baseui.message, t("base.paste.done.pointer", &[("n", Fill::N(n))]));
        // cut: copy the content selection (the last paste) and take it out
        v.base_sync();
        let pasted_sel = v.baseui.sel.clone();
        assert_eq!(pasted_sel.len(), 1);
        assert!(v.content_copy("cut"));
        assert_eq!(add_n(&v), 2);
        assert_eq!(v.baseui.message, t("base.cut.done.local", &[("n", Fill::N(1.0))]));
        // save as a stamp from page content: the chest gets the clip as a stamp tool
        let clip = v.content_clip.clone().unwrap();
        v.save_stamp("Page detail", Some(&clip)).unwrap();
        let last = v.tools.chest.last().cloned().expect("the stamp tool");
        assert_eq!(last["type"], json!("stamp"));
        assert_eq!(last["name"], json!("Page detail"));
        assert_eq!(last["content"], clip);
        assert_eq!(v.tab, "chest");
        assert_eq!(v.tools.message, t("stamp.saved", &[("tool", Fill::S("Page detail".into()))]));
        // a click with that stamp places the page content on the sheet
        v.tools.preset = Some(last.clone());
        let n_before = add_n(&v);
        v.place_stamp_tool(&last, [80.0, 90.0]);
        assert_eq!(add_n(&v), n_before + 1);
        assert_eq!(v.tools.message, t("stamp.placed", &[("tool", Fill::S("Page detail".into()))]));
        assert_eq!(v.baseui.message, t("stamp.placed", &[("tool", Fill::S("Page detail".into()))]));
        // save_stamp_action: with content selected it asks for a name first (the dialog)
        v.baseui.select(vec![shape.clone()]);
        v.save_stamp_action();
        assert!(matches!(v.dlg, Some(crate::markupedit::Dialog::StampName { content: Some(_), .. })));
    }

    #[test]
    fn markups_into_the_page_and_autosave_state() {
        let mut v = view_with_content_tool();
        let key = v.sheet_key();
        v.tick();
        let mk = |v: &mut crate::pdfview::PdfView, f: Value| -> cc_markup::model::Markup {
            let f: Map<String, Value> = f.as_object().unwrap().clone();
            let m = cc_markup::model::make_markup(&mut v.store.env, &f);
            v.store.change("test.add", |tx| tx.add(m)).unwrap()
        };
        // a rect's line work goes into the page as the page's own content (one undo step, the markup removed)
        let rect = mk(&mut v, json!({"sheet": key, "type": "rect", "rect": [50.0, 60.0, 150.0, 110.0]}));
        assert!(v.can_into_page(std::slice::from_ref(&rect)));
        assert!(v.put_into_page(std::slice::from_ref(&rect)));
        assert!(v.store.get(&rect.id).is_none());
        let adds = v.store.base.get(&key).and_then(|x| x.get("add")).and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(adds.len(), 1);
        assert_eq!(adds[0]["id"], json!(format!("m{}-0", cc_markup::js::radix36(cc_markup::js::f2u(v.store.env.now_ms)))));
        assert_eq!(v.baseui.message, t("base.into.done", &[("n", Fill::N(1.0))]));
        // text can't go in as line work: the button does not show and the action refuses
        let text = mk(&mut v, json!({"sheet": key, "type": "text", "rect": [10.0, 10.0, 100.0, 24.0], "text": "Hi"}));
        assert!(!v.can_into_page(std::slice::from_ref(&text)));
        assert!(!v.put_into_page(std::slice::from_ref(&text)));
        assert_eq!(v.tools.message, t0("base.into.cant"));
        // autosave: fileState gives the page's edits by index; restore puts them back as unsaved work
        let shape = v.baseui.cur_list.iter().find(|x| x.kind == ShownKind::Shape).expect("a shape").key.clone();
        v.baseui.select(vec![shape.clone()]);
        assert!(v.content_copy("cut")); // marks the shape deleted in the page's edits
        let saved = v.base_file_state();
        assert!(saved.get("0").is_some(), "saved={saved}");
        let edits = saved["0"]["o"].as_object().unwrap().clone();
        assert!(edits.contains_key(&shape));
        // as after reopening the file: the edits gone, then put back from the autosave
        v.store.base.clear();
        v.store.dirty_sheets.clear();
        v.base_sync();
        assert_eq!(v.base_restore(&saved), 1);
        assert!(v.store.base.contains_key(&key));
        assert!(v.store.dirty_sheets.contains(&key));
        // untrusted saved data: an empty state is skipped, a damaged one cleans to empty
        assert_eq!(v.base_restore(&json!({"0": {"o": {}, "add": []}})), 0);
        assert_eq!(v.base_restore(&json!({"0": "not a state", "9": {"o": {"x": {"del": true}}}})), 0);
    }

    #[test]
    fn content_kinds_persist_in_the_prefs() {
        let mut tools = crate::markuptools::MarkupTools::default();
        assert!(tools.prefs_json().get("contentKinds").is_none());
        tools.content_kinds = Some(vec!["shape".into(), "text".into()]);
        let prefs = tools.prefs_json();
        assert_eq!(prefs["contentKinds"], json!(["shape", "text"]));
        let mut other = crate::markuptools::MarkupTools::default();
        other.load_prefs(&prefs);
        assert_eq!(other.content_kinds, Some(vec!["shape".into(), "text".into()]));
        // a damaged list means all three (None), not a partial one
        other.load_prefs(&json!({"contentKinds": ["shape", "bogus"]}));
        assert_eq!(other.content_kinds, None);
        other.load_prefs(&json!({"contentKinds": []}));
        assert_eq!(other.content_kinds, None);
    }

    #[test]
    fn blocked_and_scan_notes() {
        let store = Store::new();
        let mut ui = BaseUi::default();
        // a sheet that is not a readable PDF is refused with the catalog's words
        ui.sync("f9", b"not a pdf", 0, "f9:0", &store, true);
        assert_eq!(ui.cur_blocker, Some("unreadable"));
        assert!(ui.blocker_text().starts_with("MarkupCraft can't read this page's content"));
        // scan note: a page that is only one picture
        let (_bytes, _store, mut ui) = setup();
        ui.cur_list.clear();
        assert_eq!(ui.scan_note(), t0("base.empty"));
    }
}
