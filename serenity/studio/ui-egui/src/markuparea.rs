//! `areacopy-ui.js` of 0.16.0 (0.8 D8.15): the Copy area tool on the sheet, over `cc_markup::areaclip`.
//!
//! Pick part of the sheet with a rectangle, an ellipse or a freeform shape and copy it as a picture: drag on the sheet
//! (the area is kept in PDF user space, the drag is in screen pixels), the bar over the sheet (shape, Include markups,
//! Resolution — as on screen, 72, 150 or 300 dpi — Copy, Copy as overlay with its colour and strength, Save as PNG),
//! Ctrl+C / Enter = Copy, Esc = no area. Copy renders the area at the resolution (lowered until the PNG fits
//! `AREA_MAX_BYTES`), makes outside an ellipse or a freeform see-through, writes the clip to the shared store `AREA_KEY`
//! (the port's localStorage, read by Paste here and by the other apps) and hands the picture to the host as a PNG; the
//! bar's "Copy as overlay" also makes the paper see-through and may give every line one colour. Save as PNG puts the
//! file in the view's outbox for the host to save.
//!
//! MRK-006 is the tool and the bar; `clipboard-ui.js`'s `currentAreaClip` / `pasteArea` branch of Paste is wired here
//! too so the `AREA_KEY` handoff pastes as an image markup at its size (on paper, or the drawing's size when both sheets
//! have a scale). The area rendering goes through `cc_io_takeoff::pdfread::render_region_rgba` (hayro) with the
//! markups flattened into the page as `write_marked_up` does for BCF snapshots; the JS's pdf.js canvas is not here.
//!
//! Spec gaps: the desktop and web windows have no image-clipboard service (only plain text), so Copy never reports the
//! system clipboard as written — the shared store (our apps) or Save as PNG is the handoff; a canvas clip's antialiased
//! edge is rasterised as 4×4 sub-scanline coverage here; the renderer's 40 Mpx cap lowers the dpi before rendering an
//! area that would pass it (the JS canvas allows up to 8000 px a side); the notes pasteboard (`onToBoard`) is wired
//! through `markupnotes.rs` `notes_place_snapshot`.

use cc_io_markup::write::{Flatten, WriteOpts, WritePage};
use cc_markup::areaclip::{AREA_KEY, AREA_MAX_BYTES, TINTS, ellipse_points, shape_box};
use cc_markup::i18n::{Fill, t, t0};
use cc_markup::js;
use cc_markup::model::{Markup, type_subject};
use egui::Pos2;
use serde_json::{Map, Value, json};

use crate::pdfview::PdfView;
use crate::theme::Tokens;

/// The shapes the tool draws (`['rect', 'ellipse', 'free']`).
pub const SHAPES: [&str; 3] = ["rect", "ellipse", "free"];
/// What the Freeform drag keeps between its points, in screen pixels (`move`: at least 3 px apart).
const FREE_STEP: f64 = 3.0;
/// The smallest picked box, in screen pixels (`up`: 4 px wide and high).
const MIN_BOX: f64 = 4.0;

/// The resolution choice: the view's own (`'screen'`) or a fixed dpi from `AREA_DPI`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dpi {
    Screen,
    Fixed(f64),
}

impl Dpi {
    pub fn json(self) -> Value {
        match self {
            Dpi::Screen => Value::from("screen"),
            Dpi::Fixed(n) => json!(n),
        }
    }
    /// The catalog's words: As on screen, or `{n} dpi`.
    pub fn label(self) -> String {
        match self {
            Dpi::Screen => t0("area.dpi.screen"),
            Dpi::Fixed(n) => t("area.dpi.n", &[("n", Fill::N(n))]),
        }
    }
}

/// The options the tool keeps (`DEFAULTS` of areacopy-ui.js): shape, include markups, resolution, overlay colour and
/// strength. The JS keeps them in `localStorage` `markupcraft.areacopy`; here they travel in the tools' prefs JSON
/// (`areaCopy`).
#[derive(Debug, Clone, PartialEq)]
pub struct AreaOpts {
    /// "rect", "ellipse" or "free"
    pub shape: String,
    pub markups: bool,
    pub dpi: Dpi,
    /// a `TINTS` colour (`""` = own colours)
    pub tint: String,
    /// 0.05–1
    pub opacity: f64,
}

impl Default for AreaOpts {
    fn default() -> Self {
        AreaOpts { shape: "rect".into(), markups: true, dpi: Dpi::Fixed(150.0), tint: "#d0312d".into(), opacity: 0.5 }
    }
}

/// A picked area: the sheet key, the shape and the outline in PDF user space (closed).
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub key: String,
    pub shape: String,
    pub pts: Vec<[f64; 2]>,
}

/// A drag in progress: the two corners and the freeform points, all in screen pixels from the page's top-left.
#[derive(Debug, Clone)]
struct Drag {
    a: [f64; 2],
    b: [f64; 2],
    pts: Vec<[f64; 2]>,
}

/// The Copy area tool's state (`installAreaCopy`'s closure).
#[derive(Debug, Clone)]
pub struct AreaCopy {
    pub opts: AreaOpts,
    pub area: Option<Area>,
    drag: Option<Drag>,
    pub busy: bool,
    /// the bar's / tool's status line
    pub message: String,
    /// the tool is on (`enter` / `leave`)
    pub active: bool,
    /// the device pixel ratio last seen (`window.devicePixelRatio`): the screen's own resolution is
    /// `zoom * 72 * dpr` dots per inch
    pub dpr: f64,
    /// the kept options changed since the host saved them
    pub prefs_dirty: bool,
}

impl Default for AreaCopy {
    fn default() -> Self {
        AreaCopy {
            opts: AreaOpts::default(),
            area: None,
            drag: None,
            busy: false,
            message: String::new(),
            active: false,
            dpr: 1.0,
            prefs_dirty: false,
        }
    }
}

/// A rendered area: the PNG data URL and bytes, points per pixel, the dpi it was actually drawn at, and whether the
/// resolution was lowered to stay under `AREA_MAX_BYTES`.
#[derive(Debug, Clone)]
struct AreaPic {
    src: String,
    png: Vec<u8>,
    pt_per_px: f64,
    dpi: f64,
    lowered: bool,
}

/// One rendered picture before encoding: straight-alpha RGBA on white, its size, the scale and the dpi.
struct AreaRendered {
    rgba: Vec<u8>,
    w: usize,
    h: usize,
    pt_per_px: f64,
    dpi: f64,
}

impl AreaCopy {
    /// The kept options as the prefs JSON writes them (`markupcraft.areacopy` in the JS).
    pub fn opts_json(&self) -> Value {
        json!({
            "shape": self.opts.shape,
            "markups": self.opts.markups,
            "dpi": self.opts.dpi.json(),
            "tint": self.opts.tint,
            "opacity": self.opts.opacity,
        })
    }

    /// Read the kept options back (untrusted: the JS spreads them over its defaults and checks shape and dpi; the
    /// other fields are cleaned here so a damaged file cannot leave the bar in an impossible state).
    pub fn load_prefs(&mut self, v: Option<&Value>) {
        let d = AreaOpts::default();
        let Some(v) = v.filter(|v| v.is_object()) else {
            self.opts = d;
            return;
        };
        let shape = match v.get("shape").and_then(Value::as_str) {
            Some(s) if SHAPES.contains(&s) => s.to_string(),
            _ => d.shape,
        };
        let markups = match v.get("markups") {
            None => d.markups,
            Some(x) => js::truthy(Some(x)),
        };
        let dpi = match v.get("dpi") {
            Some(Value::String(s)) if s == "screen" => Dpi::Screen,
            Some(x) => match number_in_dpi(x) {
                Some(n) => Dpi::Fixed(n),
                None => d.dpi,
            },
            None => d.dpi,
        };
        let tint = match v.get("tint").and_then(Value::as_str) {
            Some(c) if TINTS.contains(&c) => c.to_string(),
            _ => d.tint,
        };
        let opacity = match v.get("opacity").and_then(Value::as_f64) {
            Some(x) if x.is_finite() => x.clamp(0.05, 1.0),
            _ => d.opacity,
        };
        self.opts = AreaOpts { shape, markups, dpi, tint, opacity };
    }

    /// `enter()`: the bar opens and the status line says how to drag for the current shape.
    pub fn enter(&mut self) {
        self.active = true;
        self.message = t0(&format!("area.hint.{}", self.opts.shape));
    }

    /// `leave()`: the bar closes; the drag and the picked area are dropped.
    pub fn leave(&mut self) {
        self.active = false;
        self.drag = None;
        self.area = None;
    }

    /// `setShape(s)`: the shape buttons and the status hint (`false` for an unknown shape).
    pub fn set_shape(&mut self, s: &str) -> bool {
        if !SHAPES.contains(&s) {
            return false;
        }
        self.opts.shape = s.to_string();
        self.prefs_dirty = true;
        self.message = t0(&format!("area.hint.{s}"));
        true
    }

    /// `down(p, sx, sy)`: start a drag at screen point `s`.
    pub fn down(&mut self, s: [f64; 2]) {
        if self.busy {
            return;
        }
        self.drag = Some(Drag { a: s, b: s, pts: vec![s] });
    }

    /// `move(sx, sy)`: extend the drag; a Freeform drag keeps a point every 3 px at least.
    pub fn move_to(&mut self, s: [f64; 2]) -> bool {
        let Some(d) = self.drag.as_mut() else {
            return false;
        };
        d.b = s;
        if self.opts.shape == "free" {
            let last = d.pts.last().copied().unwrap_or(s);
            if js::hypot(s[0] - last[0], s[1] - last[1]) >= FREE_STEP {
                d.pts.push(s);
            }
        }
        true
    }

    /// `up(sx, sy)`: finish the drag; the area is the box (a rectangle, or the ellipse in it) or the closed freeform
    /// path, kept in PDF user space through `to_user`. Too small an area drops it and says so.
    pub fn up(&mut self, s: [f64; 2], key: &str, to_user: impl Fn([f64; 2]) -> [f64; 2]) {
        if self.drag.is_none() {
            return;
        }
        self.move_to(s);
        let Some(d) = self.drag.take() else { return };
        let shape = self.opts.shape.clone();
        let pts: Option<Vec<[f64; 2]>> = if shape == "free" {
            if d.pts.len() >= 3 { Some(d.pts.clone()) } else { None }
        } else {
            let box_ = [d.a[0].min(d.b[0]), d.a[1].min(d.b[1]), d.a[0].max(d.b[0]), d.a[1].max(d.b[1])];
            if box_[2] - box_[0] >= MIN_BOX && box_[3] - box_[1] >= MIN_BOX {
                Some(if shape == "ellipse" {
                    ellipse_points(box_, 96)
                } else {
                    vec![[box_[0], box_[1]], [box_[2], box_[1]], [box_[2], box_[3]], [box_[0], box_[3]]]
                })
            } else {
                None
            }
        };
        let b = pts.as_ref().and_then(|p| shape_box(p));
        let ok = !key.is_empty() && pts.is_some() && b.is_some_and(|b| b[2] - b[0] >= MIN_BOX && b[3] - b[1] >= MIN_BOX);
        let Some(pts) = pts.filter(|_| ok) else {
            self.area = None;
            self.message = t0("area.too_small");
            return;
        };
        self.area = Some(Area { key: key.to_string(), shape, pts: pts.into_iter().map(&to_user).collect() });
        self.message = t0("area.ready");
    }

    /// Esc: the area and any drag are dropped (`key` consumed).
    pub fn key_escape(&mut self) -> bool {
        if self.area.is_some() || self.drag.is_some() {
            self.area = None;
            self.drag = None;
            true
        } else {
            false
        }
    }

    /// `dragging`: a drag is in progress.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// `boxPts(a, b)`: the outline of the box being dragged (the ellipse in it with 64 points, as `paintOver` draws it).
    fn box_pts(&self, a: [f64; 2], b: [f64; 2]) -> Vec<[f64; 2]> {
        let box_ = [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
        if self.opts.shape == "ellipse" {
            ellipse_points(box_, 64)
        } else {
            vec![[box_[0], box_[1]], [box_[2], box_[1]], [box_[2], box_[3]], [box_[0], box_[3]]]
        }
    }

    /// `paintOver`'s outline in screen pixels: the drag being drawn, or the picked area when it belongs to `sheet_key`.
    pub(crate) fn overlay_pts(&self, sheet_key: &str, to_screen: impl Fn([f64; 2]) -> [f64; 2]) -> Option<Vec<[f64; 2]>> {
        if let Some(d) = &self.drag {
            return Some(if self.opts.shape == "free" { d.pts.clone() } else { self.box_pts(d.a, d.b) });
        }
        let a = self.area.as_ref().filter(|a| a.key == sheet_key)?;
        Some(a.pts.iter().map(|q| to_screen(*q)).collect())
    }
}

/// `opts.dpi`: `"screen"`, or a number/string that is 72, 150 or 300 (the JS checks `+opts.dpi`).
fn number_in_dpi(v: &Value) -> Option<f64> {
    let n = match v {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    if n.is_finite() && [72.0, 150.0, 300.0].contains(&n) { Some(n) } else { None }
}

/// `tint`'s catalog label: `area.tint.none` or `area.tint.<rrggbb>`.
fn tint_label(c: &str) -> String {
    if c.is_empty() { t0("area.tint.none") } else { t0(&format!("area.tint.{}", c.trim_start_matches('#').to_ascii_lowercase())) }
}

/// Cut the rendered area to a closed outline in pixel coordinates (the JS's canvas clip): outside is see-through
/// (RGBA 0), inside is untouched, and the edge is 4×4 sub-scanline coverage with the nonzero winding rule. `rgba` is
/// straight-alpha with the page's white background, so a partial edge keeps its colour and scales its alpha.
fn clip_polygon_rgba(rgba: &mut [u8], w: usize, h: usize, poly: &[[f64; 2]]) {
    if w == 0 || h == 0 || rgba.len() < w.saturating_mul(h).saturating_mul(4) {
        return;
    }
    if poly.len() < 3 {
        for px in rgba.chunks_exact_mut(4) {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = 0;
        }
        return;
    }
    const S: usize = 4;
    let mut cov = vec![0.0f64; w];
    for y in 0..h {
        cov.fill(0.0);
        for j in 0..S {
            #[allow(clippy::cast_precision_loss)]
            let yc = y as f64 + (j as f64 + 0.5) / S as f64;
            let mut xs: Vec<(f64, i32)> = Vec::with_capacity(poly.len());
            for k in 0..poly.len() {
                let a = poly[k];
                let b = poly[(k + 1) % poly.len()];
                if (a[1] <= yc && b[1] > yc) || (b[1] <= yc && a[1] > yc) {
                    let t = (yc - a[1]) / (b[1] - a[1]);
                    xs.push((a[0] + t * (b[0] - a[0]), if b[1] > a[1] { 1 } else { -1 }));
                }
            }
            xs.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap_or(std::cmp::Ordering::Equal));
            let mut wind = 0i32;
            let mut prev: Option<f64> = None;
            for (x, dir) in xs {
                if let Some(p) = prev
                    && wind != 0
                    && x > p
                {
                    let first = p.floor().max(0.0) as isize;
                    let last = x.ceil().min(w as f64) as isize;
                    for ix in first..last {
                        if ix < 0 || ix >= w as isize {
                            continue;
                        }
                        let lo = (ix as f64).max(p);
                        let hi = ((ix + 1) as f64).min(x);
                        if hi > lo {
                            #[allow(clippy::cast_precision_loss)]
                            let s = (hi - lo) / S as f64;
                            if let Some(c) = cov.get_mut(ix as usize) {
                                *c += s;
                            }
                        }
                    }
                }
                wind += dir;
                prev = Some(x);
            }
        }
        for (x, c) in cov.iter().enumerate() {
            let Some(px) = rgba.get_mut((y * w + x) * 4..(y * w + x) * 4 + 4) else { continue };
            let a = c.clamp(0.0, 1.0);
            if a <= 0.0 {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
                px[3] = 0;
            } else if a < 1.0 {
                let al = (f64::from(px[3]) * a).round().clamp(0.0, 255.0) as u8;
                px[3] = al;
                if al == 0 {
                    px[0] = 0;
                    px[1] = 0;
                    px[2] = 0;
                }
            }
        }
    }
}

impl PdfView {
    /// Enter / leave the Copy area tool on the tool switch (`tools-ui.js` `setTool`): entering clears the selection
    /// and says how to drag; leaving drops the drag and the area.
    pub(crate) fn area_sync(&mut self) {
        let on = self.mode != "takeoff" && self.tools.tool == "areacopy";
        if on && !self.areacopy.active {
            self.tools.sel.clear();
            self.areacopy.enter();
        } else if !on && self.areacopy.active {
            self.areacopy.leave();
        }
    }

    /// `down(p, sx, sy)`.
    pub(crate) fn area_down(&mut self, s: [f64; 2]) {
        self.areacopy.down(s);
    }

    /// `move(sx, sy)`.
    pub(crate) fn area_move(&mut self, s: [f64; 2]) -> bool {
        self.areacopy.move_to(s)
    }

    /// `up(sx, sy)`: the drag's screen points become the area in PDF user space of the open sheet.
    pub(crate) fn area_up(&mut self, s: [f64; 2]) {
        let key = self.sheet_key();
        let zoom = self.zoom;
        let tr = self.cur.pages.get(self.page).map_or([1.0, 0.0, 0.0, -1.0, 0.0, 0.0], |i| i.transform);
        let to_user = move |q: [f64; 2]| {
            let (x, y) = cc_io_takeoff::pdfread::to_pdf(&tr, q[0] / zoom, q[1] / zoom);
            [x, y]
        };
        self.areacopy.up(s, &key, to_user);
    }

    /// Esc with the tool on: no area, no drag.
    pub(crate) fn area_clear(&mut self) {
        self.areacopy.area = None;
        self.areacopy.drag = None;
    }

    /// Esc: whether the tool had an area or a drag to drop (the key is consumed).
    pub(crate) fn area_key_escape(&mut self) -> bool {
        self.areacopy.key_escape()
    }

    /// The screen's own resolution at this zoom (CSS pixels × the device pixel ratio), as dots per inch of the paper.
    pub(crate) fn area_screen_dpi(&self) -> f64 {
        (18.0f64).max(self.zoom * 72.0 * self.areacopy.dpr)
    }

    /// The newest copied area: this window's, or one another window / app put in the shared store later (`cleanAreaClip`
    /// reads it as untrusted, like a file).
    pub fn current_area_clip(&self) -> Option<Value> {
        let mut shared: Option<Value> = None;
        if let Some(store) = &self.shared
            && let Some(raw) = store.get(AREA_KEY)
        {
            let same = self
                .area_clip
                .as_ref()
                .and_then(|c| c.get("at").and_then(Value::as_str))
                .is_some_and(|at| raw.contains(&format!("\"at\":\"{at}\"")));
            if !same {
                let cleaned = cc_markup::areaclip::clean_area_clip(&Value::String(raw));
                if !cleaned.is_null() {
                    shared = Some(cleaned);
                }
            }
        }
        match (&self.area_clip, shared) {
            (None, s) => s,
            (Some(mine), None) => Some(mine.clone()),
            (Some(mine), Some(sh)) => {
                let a = mine.get("at").and_then(Value::as_str).unwrap_or("");
                let b = sh.get("at").and_then(Value::as_str).unwrap_or("");
                if b > a { Some(sh) } else { Some(mine.clone()) }
            }
        }
    }

    /// The area as a PNG that fits `AREA_MAX_BYTES`: lower the resolution until it does (6 tries, as `picture`).
    fn area_picture(&mut self, overlay: bool) -> Option<AreaPic> {
        let opts = self.areacopy.opts.clone();
        let mut dpi = match opts.dpi {
            Dpi::Screen => self.area_screen_dpi(),
            Dpi::Fixed(d) => d,
        };
        let mut lowered = false;
        for _ in 0..6 {
            // the renderer refuses rasters over its pixel cap: lower the dpi before asking (spec gap)
            if let Some(capped) = self.area_dpi_for_cap(dpi)
                && capped < dpi
            {
                dpi = capped;
                lowered = true;
            }
            let r = self.area_render(dpi, opts.markups)?;
            let AreaRendered { mut rgba, w, h, pt_per_px, dpi: used } = r;
            if overlay {
                cc_markup::areaclip::overlay_pixels(&mut rgba, 235.0, &opts.tint);
            }
            #[allow(clippy::cast_possible_truncation)]
            let (wu, hu) = (u32::try_from(w).ok()?, u32::try_from(h).ok()?);
            let png = cc_io_markup::picture::encode_png(wu, hu, &rgba)?;
            let b64 = cc_markup::imagestamp::b64_encode(&png);
            // the JS measures `(src.length - 22) * 0.75`: the base64 body × 0.75, the PNG's bytes in 3-byte groups
            #[allow(clippy::cast_precision_loss)]
            let bytes = b64.len() as f64 * 0.75;
            let src = format!("data:image/png;base64,{b64}");
            if bytes <= AREA_MAX_BYTES as f64 {
                return Some(AreaPic { src, png, pt_per_px, dpi: used, lowered });
            }
            dpi = used * (AREA_MAX_BYTES as f64 / bytes).sqrt() * 0.9;
            lowered = true;
        }
        None
    }

    /// The dpi to use so that the area's pixels stay under the renderer's `MAX_PIXELS` (None when it already does).
    fn area_dpi_for_cap(&self, dpi: f64) -> Option<f64> {
        let area = self.areacopy.area.as_ref()?;
        let info = self.cur.pages.get(self.page)?;
        let dev: Vec<[f64; 2]> = area
            .pts
            .iter()
            .map(|q| {
                let (x, y) = cc_io_takeoff::pdfread::to_viewport(&info.transform, q[0], q[1]);
                [x, y]
            })
            .collect();
        let b = shape_box(&dev)?;
        let [w, h, _] = cc_markup::areaclip::pixels_for(b[2] - b[0], b[3] - b[1], dpi, None);
        let px = w * h;
        let cap = cc_takeoff::matcher::MAX_PIXELS as f64;
        if px <= cap { None } else { Some(dpi * (cap / px).sqrt() * 0.999) }
    }

    /// The area as RGBA at `dpi`: the page (the working copy with its page-content edits when there are any) rendered
    /// through the crop transform, the markups flattened into it when `markups` (the shown markups of this sheet), then
    /// cut to the shape (outside see-through).
    fn area_render(&mut self, dpi: f64, markups: bool) -> Option<AreaRendered> {
        let area = self.areacopy.area.as_ref()?.clone();
        let info = self.cur.pages.get(self.page)?.clone();
        let dev: Vec<[f64; 2]> = area
            .pts
            .iter()
            .map(|q| {
                let (x, y) = cc_io_takeoff::pdfread::to_viewport(&info.transform, q[0], q[1]);
                [x, y]
            })
            .collect();
        let b = shape_box(&dev)?;
        let (bw, bh) = (b[2] - b[0], b[3] - b[1]);
        if !(bw > 0.0 && bh > 0.0) {
            return None;
        }
        let [wf, hf, d] = cc_markup::areaclip::pixels_for(bw, bh, dpi, None);
        let w = usize::try_from(wf as i64).ok().filter(|w| *w > 0)?;
        let h = usize::try_from(hf as i64).ok().filter(|h| *h > 0)?;
        let sc = w as f64 / bw;
        let annots = !self.cur.annots_drawn.get(self.page).copied().unwrap_or(false);
        // the markups are flattened into this sheet's page and rendered with it (the BCF snapshot path)
        let mut owned: Option<cc_io_takeoff::pdfread::Doc> = None;
        if markups {
            let key = self.sheet_key();
            // the shown markups, as the JS's `markupLists` draws them; a locked one is unlocked in the throwaway copy so
            // the writer flattens it too (the JS paints the locked markup's display list the same way)
            let list: Vec<Markup> = self
                .store
                .on_sheet(&key)
                .into_iter()
                .filter(|m| self.store.shown(m) && m.kind != "foreign")
                .map(|m| {
                    let mut m = m.clone();
                    m.locked = false;
                    m
                })
                .collect();
            if !list.is_empty() {
                let legends = self
                    .store
                    .on_sheet(&key)
                    .into_iter()
                    .filter(|m| m.kind == "legend")
                    .map(|m| (m.id.clone(), crate::markupedit::legend_of(&self.store, m)))
                    .collect();
                let page = WritePage {
                    index: self.page,
                    markups: list,
                    badge: self.badge_of(self.page),
                    cal: self.store.calibrations.get(&key).cloned(),
                    legends,
                    ..Default::default()
                };
                let opts = WriteOpts {
                    pages: vec![page],
                    remove_refs: self.cur.remove_refs.clone(),
                    flatten: Flatten::All,
                    now_ms: self.now(),
                    ..Default::default()
                };
                let src = self.cur.base_work.as_deref().unwrap_or(&self.cur.bytes);
                let (pdf, _) = cc_io_markup::write::write_marked_up(src, &opts).ok()?;
                owned = Some(cc_io_takeoff::pdfread::open(&pdf).ok()?);
            }
        }
        let doc = owned.as_ref().unwrap_or_else(|| self.cur.base_doc.as_ref().unwrap_or(&self.cur.doc));
        let mut rgba = cc_io_takeoff::pdfread::render_region_rgba(doc, self.page, sc, (b[0], b[1]), (w, h), annots).ok()?;
        if area.shape != "rect" {
            let poly: Vec<[f64; 2]> = dev.iter().map(|q| [(q[0] - b[0]) * sc, (q[1] - b[1]) * sc]).collect();
            clip_polygon_rgba(&mut rgba, w, h, &poly);
        }
        Some(AreaRendered { rgba, w, h, pt_per_px: 1.0 / sc, dpi: d })
    }

    /// `copy(overlay)`: the area as a clip; lower the resolution until the PNG fits, write the clip to `AREA_KEY`, keep
    /// it for Paste, and say what happened. None when there is no area, the area is on another sheet, or it failed.
    pub(crate) fn area_copy(&mut self, overlay: bool) -> Option<Value> {
        let Some(area) = self.areacopy.area.clone() else {
            self.areacopy.message = t0("area.need");
            return None;
        };
        if self.areacopy.busy {
            return None;
        }
        if area.key != self.sheet_key() {
            self.areacopy.area = None;
            self.areacopy.message = t0("area.need");
            return None;
        }
        self.areacopy.busy = true;
        self.areacopy.message = t0("area.making");
        let out = self.area_copy_inner(&area, overlay);
        self.areacopy.busy = false;
        out
    }

    fn area_copy_inner(&mut self, area: &Area, overlay: bool) -> Option<Value> {
        let Some(pic) = self.area_picture(overlay) else {
            self.areacopy.message = t0("area.failed");
            return None;
        };
        let key = self.sheet_key();
        let cal = self.store.calibrations.get(&key).cloned();
        let label = t0(if overlay { "area.label.overlay" } else { "area.label" });
        let real = cal.as_ref().map(|c| json!({ "mmPerPx": c.mm_per_pt * pic.pt_per_px, "unit": c.unit }));
        let overlay_v =
            if overlay { json!({ "opacity": self.areacopy.opts.opacity, "tint": self.areacopy.opts.tint }) } else { Value::Null };
        self.tick();
        let now_iso = self.store.env.now_iso();
        let fields = json!({
            "app": "markupcraft",
            "source": crate::markupedit::TAB,
            "sheet": key,
            "label": label,
            "src": pic.src,
            "ptPerPx": pic.pt_per_px,
            "real": real,
            "overlay": overlay_v,
            "shape": area.shape,
        });
        let clip = cc_markup::areaclip::make_area_clip(&fields, &now_iso);
        if clip.is_null() {
            self.areacopy.message = t0("area.failed");
            return None;
        }
        let mut shared = false;
        if let Some(store) = &self.shared
            && let Ok(text) = serde_json::to_string(&clip)
            && store.set(AREA_KEY, &text).is_ok()
        {
            shared = true;
        }
        // the system clipboard: no image clipboard service in the port (only text), so never reported as written
        let system = false;
        self.area_clip = Some(clip.clone());
        self.paste_run = (String::new(), 0);
        let n = js::round(pic.dpi);
        let w = clip.get("px").and_then(|p| p.get(0)).and_then(Value::as_f64).unwrap_or(0.0);
        let h = clip.get("px").and_then(|p| p.get(1)).and_then(Value::as_f64).unwrap_or(0.0);
        let mut msg =
            t(if overlay { "area.copied.overlay" } else { "area.copied" }, &[("w", Fill::N(w)), ("h", Fill::N(h)), ("dpi", Fill::N(n))]);
        msg.push(' ');
        msg.push_str(&t0(if system {
            "area.copied.system"
        } else if shared {
            "area.copied.apps"
        } else {
            "area.copied.tab"
        }));
        if pic.lowered {
            msg.push(' ');
            msg.push_str(&t("area.lowered", &[("dpi", Fill::N(n))]));
        }
        if cal.is_none() {
            msg.push(' ');
            msg.push_str(&t0("area.no_scale"));
        }
        self.areacopy.message = msg;
        Some(clip)
    }

    /// `savePng()`: the area as a PNG file in the outbox for the host to save; does not touch the clipboard.
    pub(crate) fn area_save_png(&mut self) -> bool {
        if self.areacopy.area.is_none() {
            self.areacopy.message = t0("area.need");
            return false;
        }
        if self.areacopy.busy {
            return false;
        }
        self.areacopy.busy = true;
        let out = self.area_save_png_inner();
        self.areacopy.busy = false;
        out
    }

    fn area_save_png_inner(&mut self) -> bool {
        let Some(pic) = self.area_picture(false) else {
            self.areacopy.message = t0("area.failed");
            return false;
        };
        let title = self.cur.title(&self.store, self.page);
        let title = if title.is_empty() { "sheet".to_string() } else { title };
        let title = js::slice16(&title, 60);
        let name = format!("{}.png", t("area.png.name", &[("sheet", Fill::S(title))]));
        self.outbox.push((name, pic.png));
        let n = js::round(pic.dpi);
        self.areacopy.message = t("area.png.done", &[("dpi", Fill::N(n))]);
        true
    }

    /// `toBoard()`: the area as a picture beside the sheet (0.9 NOTES.1) without touching the clipboard or the
    /// shared store: the clip's fields as `makeAreaClip` builds them (`real`/`overlay` null), handed to the notes
    /// pasteboard's `notes_place_snapshot`.
    pub(crate) fn area_to_board(&mut self) -> bool {
        let Some(area) = self.areacopy.area.clone() else {
            self.areacopy.message = t0("area.need");
            return false;
        };
        if self.areacopy.busy {
            return false;
        }
        if area.key != self.sheet_key() {
            self.areacopy.area = None;
            self.areacopy.message = t0("area.need");
            return false;
        }
        self.areacopy.busy = true;
        self.areacopy.message = t0("area.making");
        let out = self.area_to_board_inner(&area);
        self.areacopy.busy = false;
        out
    }

    fn area_to_board_inner(&mut self, area: &Area) -> bool {
        let Some(pic) = self.area_picture(false) else {
            self.areacopy.message = t0("area.failed");
            return false;
        };
        let key = self.sheet_key();
        let label = t0("area.label");
        self.tick();
        let now_iso = self.store.env.now_iso();
        let fields = json!({
            "app": "markupcraft",
            "source": crate::markupedit::TAB,
            "sheet": key,
            "label": label,
            "src": pic.src,
            "ptPerPx": pic.pt_per_px,
            "real": Value::Null,
            "overlay": Value::Null,
            "shape": area.shape,
        });
        let clip = cc_markup::areaclip::make_area_clip(&fields, &now_iso);
        if clip.is_null() {
            self.areacopy.message = t0("area.failed");
            return false;
        }
        let made = self.notes_place_snapshot(&clip).is_some();
        if made {
            // the status line shows the copy area tool's message while it is on (`lib.rs`)
            self.areacopy.message = t0("pnotes.snapshot.done");
        }
        made
    }

    /// `pasteArea(ac, how, pt)`: a copied area as an image markup at its size — the same size on paper, or the
    /// drawing's size when both sheets have a scale — with an overlay's strength in its style. One undo step.
    pub(crate) fn paste_area(&mut self, ac: &Value, how: &str, pt: Option<[f64; 2]>) -> bool {
        let key = self.sheet_key();
        self.settle();
        if self.tools.tool != "select" {
            self.tools.set_tool(&mut self.store, &key, "select");
            self.area_sync();
        }
        let cal = self.store.calibrations.get(&key).cloned();
        let real = ac.get("real").and_then(|r| r.get("mmPerPx")).and_then(Value::as_f64);
        let k = match (real, &cal) {
            (Some(mm), Some(c)) if c.mm_per_pt != 0.0 && mm.is_finite() => mm / c.mm_per_pt,
            _ => ac.get("ptPerPx").and_then(Value::as_f64).unwrap_or(1.0),
        };
        let w = ac.get("px").and_then(|p| p.get(0)).and_then(Value::as_f64).unwrap_or(1.0) * k;
        let h = ac.get("px").and_then(|p| p.get(1)).and_then(Value::as_f64).unwrap_or(1.0) * k;
        let at = ac.get("at").and_then(Value::as_str).unwrap_or("").to_string();
        let run = format!("area|{at}|{key}");
        self.paste_run = if self.paste_run.0 == run { (run, self.paste_run.1.saturating_add(1)) } else { (run, 1) };
        let center = if how == "pointer" && pt.is_some() {
            pt.unwrap_or([0.0, 0.0])
        } else {
            let steps = f64::from(self.paste_run.1.saturating_sub(1));
            let d = self.screen_step(crate::markupedit::PASTE_STEP * steps);
            let m = self.view_center();
            [m[0] + d[0], m[1] + d[1]]
        };
        let rect = cc_markup::imagestamp::place_rect(center, w, h, self.page_rot());
        let mut g = Map::new();
        g.insert("sheet".into(), Value::String(key.clone()));
        g.insert("author".into(), Value::String(self.tools.author.clone()));
        g.insert("type".into(), Value::String("image".into()));
        g.insert("rect".into(), json!(rect));
        g.insert("img".into(), Value::String(ac.get("src").and_then(Value::as_str).unwrap_or("").to_string()));
        let label = ac.get("label").and_then(Value::as_str).unwrap_or("");
        g.insert("label".into(), Value::String(if label.is_empty() { t0("area.label") } else { label.to_string() }));
        g.insert("subject".into(), Value::String(type_subject("image")));
        let overlay = ac.get("overlay").filter(|o| !o.is_null());
        if let Some(o) = overlay {
            let op = o.get("opacity").and_then(Value::as_f64).unwrap_or(0.5);
            g.insert("style".into(), json!({ "opacity": op }));
        }
        self.tick();
        let m = cc_markup::model::make_markup(&mut self.store.env, &g);
        let undo = t0(if overlay.is_some() { "area.paste.undo.overlay" } else { "area.paste.undo" });
        let added = self.store.change(&undo, |tx| Ok(tx.add(m)?.id));
        match added {
            Ok(id) => self.tools.sel = vec![id],
            Err(e) => {
                self.tools.message = e.to_string();
                return false;
            }
        }
        let mut msg = t0(if overlay.is_some() { "area.paste.done.overlay" } else { "area.paste.done" });
        msg.push(' ');
        msg.push_str(&t0(if real.is_some() && cal.is_some() { "area.paste.real" } else { "area.paste.paper" }));
        msg.push(' ');
        msg.push_str(&t0("area.paste.lineup"));
        self.tools.message = msg;
        true
    }

    /// The Copy area bar over the sheet (shown while the tool is on, like the Arc tool's method row): the shape
    /// buttons, Include markups, Resolution, Copy, Save as PNG, and the overlay group (Copy as overlay, Color,
    /// Strength).
    pub(crate) fn area_bar(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        let has = self.areacopy.area.is_some() && !self.areacopy.busy;
        egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(t0("area.bar")).small().color(t.text_dim));
                for s in SHAPES {
                    if ui.selectable_label(self.areacopy.opts.shape == s, t0(&format!("area.shape.{s}"))).clicked() {
                        self.areacopy.set_shape(s);
                    }
                }
                ui.separator();
                let mut markups = self.areacopy.opts.markups;
                if ui.checkbox(&mut markups, t0("area.markups")).changed() {
                    self.areacopy.opts.markups = markups;
                    self.areacopy.prefs_dirty = true;
                }
                let l = ui.label(egui::RichText::new(t0("area.dpi")).small());
                let cur = self.areacopy.opts.dpi;
                egui::ComboBox::from_id_salt("mc-area-dpi")
                    .selected_text(cur.label())
                    .show_ui(ui, |ui| {
                        for d in [Dpi::Screen, Dpi::Fixed(72.0), Dpi::Fixed(150.0), Dpi::Fixed(300.0)] {
                            if ui.selectable_label(cur == d, d.label()).clicked() {
                                self.areacopy.opts.dpi = d;
                                self.areacopy.prefs_dirty = true;
                            }
                        }
                    })
                    .response
                    .labelled_by(l.id);
                ui.separator();
                if ui.add_enabled(has, egui::Button::new(t0("area.copy"))).clicked() {
                    self.area_copy(false);
                }
                if ui.add_enabled(has, egui::Button::new(t0("area.png"))).clicked() {
                    self.area_save_png();
                }
                if ui.add_enabled(has, egui::Button::new(t0("pnotes.snapshot.bar"))).clicked() {
                    self.area_to_board();
                }
                ui.separator();
                if ui.add_enabled(has, egui::Button::new(t0("area.overlay"))).clicked() {
                    self.area_copy(true);
                }
                let lt = ui.label(egui::RichText::new(t0("area.tint")).small());
                let tint = self.areacopy.opts.tint.clone();
                egui::ComboBox::from_id_salt("mc-area-tint")
                    .selected_text(tint_label(&tint))
                    .show_ui(ui, |ui| {
                        for c in TINTS {
                            if ui.selectable_label(tint == c, tint_label(c)).clicked() {
                                self.areacopy.opts.tint = c.to_string();
                                self.areacopy.prefs_dirty = true;
                            }
                        }
                    })
                    .response
                    .labelled_by(lt.id);
                let lc = ui.label(egui::RichText::new(t0("area.opacity")).small());
                let mut pct = js::round(self.areacopy.opts.opacity * 100.0);
                if ui
                    .push_id("mc-area-opacity", |ui| ui.add(egui::Slider::new(&mut pct, 10.0..=100.0).step_by(5.0).show_value(false)))
                    .inner
                    .labelled_by(lc.id)
                    .changed()
                {
                    self.areacopy.opts.opacity = (pct.round() / 100.0).clamp(0.05, 1.0);
                    self.areacopy.prefs_dirty = true;
                }
                ui.label(egui::RichText::new(format!("{}%", pct.round() as i64)).small());
            });
        });
    }

    /// `paintOver`: the outline being dragged, or the area picked on this sheet — an 8 % fill and a 1.25 px dashed
    /// stroke in the action colour (dash 5, gap 4).
    pub(crate) fn area_paint(&self, painter: &egui::Painter, origin: Pos2, t: &Tokens) {
        let key = self.sheet_key();
        let zoom = self.zoom;
        let tr = self.cur.pages.get(self.page).map_or([1.0, 0.0, 0.0, -1.0, 0.0, 0.0], |i| i.transform);
        let to_screen = move |q: [f64; 2]| {
            let (x, y) = cc_io_takeoff::pdfread::to_viewport(&tr, q[0], q[1]);
            [x * zoom, y * zoom]
        };
        let Some(pts) = self.areacopy.overlay_pts(&key, to_screen) else { return };
        if pts.len() < 2 {
            return;
        }
        let screen: Vec<Pos2> = pts
            .iter()
            .filter_map(|q| {
                let x = q[0].is_finite() && q[1].is_finite();
                x.then(|| origin + egui::Vec2::new(q[0] as f32, q[1] as f32))
            })
            .collect();
        if screen.len() < 2 {
            return;
        }
        painter.add(egui::Shape::convex_polygon(screen.clone(), t.accent.gamma_multiply(0.08), egui::Stroke::NONE));
        let mut closed = screen.clone();
        closed.push(screen[0]);
        for s in egui::Shape::dashed_line(&closed, egui::Stroke::new(1.25, t.accent), 5.0, 4.0) {
            painter.add(s);
        }
    }
}

/// Run `markup.area`: "" (the hint) | shape:rect|ellipse|free | markups:on|off | dpi:screen|72|150|300 |
/// tint:#rrggbb|none | opacity:0.05..1 | copy | overlay | png | clear. The drag comes through `markup.tool=areacopy`
/// and `markup.down` / `markup.move` / `markup.up`; Enter copies, Esc clears.
pub fn run(p: &mut PdfView, name: &str) -> Result<(), String> {
    let (k, arg) = name.split_once(':').unwrap_or((name, ""));
    match k {
        "" => {
            p.areacopy.message = t0(&format!("area.hint.{}", p.areacopy.opts.shape));
            Ok(())
        }
        "shape" => {
            if p.areacopy.set_shape(arg) {
                Ok(())
            } else {
                Err(format!("markup.area: unknown shape {arg} (rect, ellipse, free)"))
            }
        }
        "markups" => {
            p.areacopy.opts.markups = match arg {
                "on" | "true" | "1" => true,
                "off" | "false" | "0" => false,
                _ => return Err(format!("markup.area: markups:{arg} (on, off)")),
            };
            p.areacopy.prefs_dirty = true;
            Ok(())
        }
        "dpi" => {
            p.areacopy.opts.dpi = match arg {
                "screen" => Dpi::Screen,
                "72" => Dpi::Fixed(72.0),
                "150" => Dpi::Fixed(150.0),
                "300" => Dpi::Fixed(300.0),
                _ => return Err(format!("markup.area: dpi:{arg} (screen, 72, 150, 300)")),
            };
            p.areacopy.prefs_dirty = true;
            Ok(())
        }
        "tint" => {
            let c = if arg == "none" { "" } else { arg };
            if !TINTS.contains(&c) {
                return Err(format!("markup.area: unknown tint {arg} (none, {})", TINTS[1..].join(", ")));
            }
            p.areacopy.opts.tint = c.to_string();
            p.areacopy.prefs_dirty = true;
            Ok(())
        }
        "opacity" => {
            let v: f64 = arg.parse().map_err(|_| format!("markup.area: opacity:{arg} (0.05..1)"))?;
            if !v.is_finite() || !(0.05..=1.0).contains(&v) {
                return Err(format!("markup.area: opacity:{arg} (0.05..1)"));
            }
            p.areacopy.opts.opacity = v;
            p.areacopy.prefs_dirty = true;
            Ok(())
        }
        "copy" => {
            p.area_copy(false);
            Ok(())
        }
        "overlay" => {
            p.area_copy(true);
            Ok(())
        }
        "png" => {
            p.area_save_png();
            Ok(())
        }
        "clear" | "esc" => {
            p.area_clear();
            Ok(())
        }
        other => Err(format!(
            "markup.area: unknown action {other} (shape:rect|ellipse|free, markups:on|off, dpi:screen|72|150|300, tint:#rrggbb|none, opacity:V, copy, overlay, png, clear)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_markup::model::Store;
    use cc_markup::units::Cal;
    use serde_json::Value;

    fn fixture() -> Vec<u8> {
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/markupcraft/io-markup/tests/data/base-content-1.pdf"))
            .expect("base-content-1.pdf")
    }

    fn view() -> PdfView {
        let bytes = fixture();
        let mut v = PdfView::open("base.pdf", &bytes).expect("opens");
        let key = v.sheet_key();
        v.tools.set_tool(&mut v.store, &key, "areacopy");
        v.area_sync();
        v
    }

    fn cal50() -> Cal {
        Cal { mm_per_pt: 25.4 / 72.0 * 50.0, unit: "mm".into(), label: "1:50".into() }
    }

    fn cal100() -> Cal {
        Cal { mm_per_pt: 25.4 / 72.0 * 100.0, unit: "mm".into(), label: "1:100".into() }
    }

    #[test]
    fn drag_picks_rectangle_ellipse_and_freeform_in_user_space() {
        let mut v = view();
        assert!(v.areacopy.active);
        assert_eq!(v.areacopy.message, t0("area.hint.rect"));
        assert_eq!(v.areacopy.opts, AreaOpts::default());
        let key = v.sheet_key();
        // a rectangle from PDF (20, 20) to (120, 60)
        let a = v.screen_of([20.0, 20.0]);
        let b = v.screen_of([120.0, 60.0]);
        v.area_down(a);
        assert!(v.areacopy.dragging());
        assert!(v.area_move(b));
        v.area_up(b);
        let area = v.areacopy.area.clone().expect("an area");
        assert_eq!(area.key, key);
        assert_eq!(area.shape, "rect");
        assert_eq!(area.pts.len(), 4);
        let bx = shape_box(&area.pts).unwrap();
        assert!((bx[0] - 20.0).abs() < 1e-6 && (bx[1] - 20.0).abs() < 1e-6, "{bx:?}");
        assert!((bx[2] - 120.0).abs() < 1e-6 && (bx[3] - 60.0).abs() < 1e-6, "{bx:?}");
        assert_eq!(v.areacopy.message, t0("area.ready"));
        // too small: a 1 px drag drops the area and says so
        v.area_down(a);
        v.area_move([a[0] + 1.0, a[1] + 1.0]);
        v.area_up([a[0] + 1.0, a[1] + 1.0]);
        assert!(v.areacopy.area.is_none());
        assert_eq!(v.areacopy.message, t0("area.too_small"));
        // ellipse: the ellipse in the box, 96 points
        assert!(v.areacopy.set_shape("ellipse"));
        assert_eq!(v.areacopy.message, t0("area.hint.ellipse"));
        v.area_down(a);
        v.area_move(b);
        v.area_up(b);
        let e = v.areacopy.area.clone().expect("an ellipse");
        assert_eq!(e.shape, "ellipse");
        assert_eq!(e.pts.len(), 96);
        // freeform: only points at least 3 px apart, needs 3 points
        assert!(v.areacopy.set_shape("free"));
        v.area_down(a);
        v.area_move([a[0] + 1.0, a[1]]);
        v.area_move([a[0] + 10.0, a[1]]);
        v.area_move([a[0] + 10.0, a[1] + 10.0]);
        assert_eq!(v.areacopy.drag.as_ref().map(|d| d.pts.len()), Some(3));
        v.area_up([a[0] + 10.0, a[1] + 10.0]);
        let f = v.areacopy.area.clone().expect("a freeform area");
        assert_eq!(f.shape, "free");
        assert!(f.pts.len() >= 3);
        // Esc drops the area; a second Esc has nothing to consume
        assert!(v.area_key_escape());
        assert!(v.areacopy.area.is_none());
        assert!(!v.area_key_escape());
        // leaving the tool drops the area and the bar
        assert!(v.areacopy.set_shape("rect"));
        v.area_down(a);
        v.area_move(b);
        v.area_up(b);
        assert!(v.areacopy.area.is_some());
        v.tools.set_tool(&mut v.store, &key, "select");
        v.area_sync();
        assert!(!v.areacopy.active);
        assert!(v.areacopy.area.is_none());
        assert_eq!(v.areacopy.opts.shape, "rect");
    }

    #[test]
    fn opts_round_trip_and_clean_hostile_prefs() {
        let mut a = AreaCopy::default();
        assert_eq!(a.opts_json(), json!({"shape":"rect","markups":true,"dpi":150.0,"tint":"#d0312d","opacity":0.5}));
        assert!(a.set_shape("ellipse"));
        assert!(a.prefs_dirty);
        a.opts.markups = false;
        a.opts.dpi = Dpi::Fixed(300.0);
        a.opts.tint = "#1e48c8".into();
        a.opts.opacity = 0.75;
        let p = a.opts_json();
        let mut b = AreaCopy::default();
        b.load_prefs(Some(&p));
        assert_eq!(b.opts, a.opts);
        // "screen" survives the round trip, as does a numeric string
        b.opts.dpi = Dpi::Screen;
        let mut c = AreaCopy::default();
        c.load_prefs(Some(&b.opts_json()));
        assert_eq!(c.opts.dpi, Dpi::Screen);
        c.load_prefs(Some(&json!({"dpi": "150"})));
        assert_eq!(c.opts.dpi, Dpi::Fixed(150.0));
        // damaged values fall back the way the JS defaults and its validators do
        c.opts = AreaOpts::default();
        c.load_prefs(Some(&json!({"shape": "blob", "dpi": 99, "tint": "red", "opacity": "x", "markups": false})));
        assert_eq!(c.opts.shape, "rect");
        assert_eq!(c.opts.dpi, Dpi::Fixed(150.0));
        assert_eq!(c.opts.tint, "#d0312d");
        assert_eq!(c.opts.opacity, 0.5);
        assert!(!c.opts.markups);
        c.load_prefs(None);
        assert_eq!(c.opts, AreaOpts::default());
        // the command's options agree with the catalog's validation
        let mut v = view();
        assert!(run(&mut v, "shape:ellipse").is_ok());
        assert!(run(&mut v, "shape:blob").is_err());
        assert!(run(&mut v, "markups:off").is_ok());
        assert!(run(&mut v, "dpi:screen").is_ok());
        assert!(run(&mut v, "tint:#1b8a3a").is_ok());
        assert!(run(&mut v, "tint:none").is_ok());
        assert!(run(&mut v, "tint:bogus").is_err());
        assert!(run(&mut v, "opacity:0.75").is_ok());
        assert!(run(&mut v, "opacity:7").is_err());
        assert_eq!(v.areacopy.opts.shape, "ellipse");
        assert!(!v.areacopy.opts.markups);
        assert_eq!(v.areacopy.opts.dpi, Dpi::Screen);
        assert_eq!(v.areacopy.opts.tint, "");
        assert_eq!(v.areacopy.opts.opacity, 0.75);
    }

    #[test]
    fn copy_renders_the_area_and_writes_the_area_key() {
        let (svc, mem) = cc_recovery::memory();
        let shared = crate::SharedStore::new(svc);
        let mut v = view();
        v.shared = Some(shared.clone());
        v.areacopy.opts.dpi = Dpi::Fixed(150.0);
        let a = v.screen_of([20.0, 20.0]);
        let b = v.screen_of([120.0, 60.0]);
        v.area_down(a);
        v.area_move(b);
        v.area_up(b);
        let clip = v.area_copy(false).expect("a clip");
        assert_eq!(clip["format"], json!("cadcraft-area-clip"));
        assert_eq!(clip["v"], json!(1));
        assert_eq!(clip["app"], json!("markupcraft"));
        assert_eq!(clip["source"], json!(crate::markupedit::TAB));
        assert_eq!(clip["sheet"], json!(v.sheet_key()));
        assert_eq!(clip["label"], json!(t0("area.label")));
        assert_eq!(clip["shape"], json!("rect"));
        // 100 × 40 pt at 150 dpi = 208 × 83 px
        assert_eq!(clip["px"], json!([208, 83]));
        let src = clip["src"].as_str().expect("a data URL");
        assert!(src.starts_with("data:image/png;base64,"));
        assert_eq!(cc_markup::areaclip::png_size(src), Some([208, 83]));
        let (w, h, rgba) = cc_io_markup::picture::decode_rgba(src).expect("decodes");
        assert_eq!((w, h), (208, 83));
        assert!(rgba.len() == 208 * 83 * 4);
        // opaque white page (rectangle: nothing is cut)
        assert!(rgba.chunks_exact(4).all(|px| px[3] == 255));
        assert!((clip["ptPerPx"].as_f64().unwrap() - 100.0 / 208.0).abs() < 1e-12);
        assert_eq!(clip["real"], Value::Null, "the sheet has no scale");
        assert_eq!(clip["overlay"], Value::Null);
        assert!(clip["at"].as_str().is_some_and(|s| s.ends_with('Z')));
        // the handoff: the shared store holds the clip under AREA_KEY, and the window keeps it
        let raw = shared.get(AREA_KEY).expect("the clip in the shared store");
        assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), clip);
        assert_eq!(v.area_clip.as_ref(), Some(&clip));
        assert_eq!(v.paste_run, (String::new(), 0));
        let n = t("area.copied", &[("w", Fill::N(208.0)), ("h", Fill::N(83.0)), ("dpi", Fill::N(150.0))]);
        assert_eq!(v.areacopy.message, format!("{n} {} {}", t0("area.copied.apps"), t0("area.no_scale")));
        // no shared store: the clip stays in this window and the status says so
        v.shared = None;
        v.area_clip = None;
        let clip2 = v.area_copy(false).expect("a clip");
        let n2 = t("area.copied", &[("w", Fill::N(208.0)), ("h", Fill::N(83.0)), ("dpi", Fill::N(150.0))]);
        assert_eq!(v.areacopy.message, format!("{n2} {} {}", t0("area.copied.tab"), t0("area.no_scale")));
        assert_eq!(clip2["px"], json!([208, 83]));
        // no area: says what to do; an area from another sheet is dropped
        v.area_clear();
        assert!(v.area_copy(false).is_none());
        assert_eq!(v.areacopy.message, t0("area.need"));
        v.area_down(a);
        v.area_move(b);
        v.area_up(b);
        if let Some(a) = v.areacopy.area.as_mut() {
            a.key = "f9:9".into();
        }
        assert!(v.area_copy(false).is_none());
        assert!(v.areacopy.area.is_none());
        assert_eq!(v.areacopy.message, t0("area.need"));
        drop(mem);
    }

    #[test]
    fn overlay_real_and_shape_cut() {
        let mut v = view();
        let key = v.sheet_key();
        v.store.calibrations.insert(key.clone(), cal50());
        v.areacopy.opts.dpi = Dpi::Fixed(72.0);
        v.areacopy.opts.tint = "#1e48c8".into();
        v.areacopy.opts.opacity = 0.75;
        // a markup on the sheet so the overlay has ink to keep
        let mut g = Map::new();
        g.insert("type".into(), json!("rect"));
        g.insert("sheet".into(), json!(key));
        g.insert("rect".into(), json!([40.0, 30.0, 90.0, 70.0]));
        let m = cc_markup::model::make_markup(&mut v.store.env, &g);
        let _ = v.store.change("add", |tx| Ok(tx.add(m)?.id));
        let a = v.screen_of([20.0, 20.0]);
        let b = v.screen_of([120.0, 60.0]);
        v.area_down(a);
        v.area_move(b);
        v.area_up(b);
        let clip = v.area_copy(true).expect("an overlay clip");
        assert_eq!(clip["label"], json!(t0("area.label.overlay")));
        assert_eq!(clip["overlay"], json!({"opacity": 0.75, "tint": "#1e48c8"}));
        let real = &clip["real"];
        let mm = real["mmPerPx"].as_f64().expect("mmPerPx");
        assert!((mm - cal50().mm_per_pt * clip["ptPerPx"].as_f64().unwrap()).abs() < 1e-9);
        assert_eq!(real["unit"], json!("mm"));
        // dpi was set to 72 above, so 100 × 40 pt = 100 × 40 px
        let n = t("area.copied.overlay", &[("w", Fill::N(100.0)), ("h", Fill::N(40.0)), ("dpi", Fill::N(72.0))]);
        assert_eq!(v.areacopy.message, format!("{n} {}", t0("area.copied.tab")), "{}", v.areacopy.message);
        assert!(!v.areacopy.message.contains(&t0("area.no_scale")));
        // the overlay pixels: the paper is see-through and every showing pixel takes the tint
        let src = clip["src"].as_str().unwrap();
        let (w, h, rgba) = cc_io_markup::picture::decode_rgba(src).expect("decodes");
        assert_eq!((w, h), (100, 40));
        let shown = rgba.chunks_exact(4).filter(|px| px[3] > 0).count();
        assert!(shown > 0, "the markup shows in the overlay");
        assert!(shown < 100 * 40, "the white paper is see-through");
        assert!(rgba.chunks_exact(4).all(|px| px[0] == 0x1e && px[1] == 0x48 && px[2] == 0xc8));
        // an ellipse: outside is see-through, inside is opaque (page unmarked)
        v.areacopy.set_shape("ellipse");
        v.areacopy.opts.markups = false;
        v.areacopy.opts.dpi = Dpi::Fixed(72.0);
        v.area_clear();
        v.area_down(a);
        v.area_move(b);
        v.area_up(b);
        let clip = v.area_copy(false).expect("an ellipse clip");
        assert_eq!(clip["shape"], json!("ellipse"));
        let src = clip["src"].as_str().unwrap();
        let (w, h, rgba) = cc_io_markup::picture::decode_rgba(src).expect("decodes");
        let at = |x: usize, y: usize| rgba.get((y * w as usize + x) * 4 + 3).copied().unwrap_or(255);
        assert_eq!(at(0, 0), 0, "the box corner is outside the ellipse");
        assert_eq!(at((w - 1) as usize, (h - 1) as usize), 0);
        assert_eq!(at((w / 2) as usize, (h / 2) as usize), 255, "the middle is inside");
    }

    #[test]
    fn save_png_writes_a_file_and_the_area_pastes_at_its_size() {
        let (svc, mem) = cc_recovery::memory();
        let shared = crate::SharedStore::new(svc);
        let mut v = view();
        v.shared = Some(shared.clone());
        v.store.calibrations.insert(v.sheet_key(), cal50());
        v.areacopy.opts.dpi = Dpi::Fixed(72.0);
        let a = v.screen_of([20.0, 20.0]);
        let b = v.screen_of([120.0, 60.0]);
        v.area_down(a);
        v.area_move(b);
        v.area_up(b);
        // Save as PNG: the file joins the outbox, named for the sheet, and the clipboard is not touched
        assert!(v.area_save_png());
        assert_eq!(v.outbox.len(), 1);
        let title = v.cur.title(&v.store, v.page);
        let title = if title.is_empty() { "sheet".to_string() } else { js::slice16(&title, 60) };
        assert_eq!(v.outbox[0].0, format!("{}.png", t("area.png.name", &[("sheet", Fill::S(title))])));
        assert!(v.outbox[0].1.starts_with(&[0x89, 0x50, 0x4e, 0x47]));
        assert_eq!(v.areacopy.message, t("area.png.done", &[("dpi", Fill::N(72.0))]));
        assert!(v.area_clip.is_none());
        // copy on this sheet (1:50), then paste on a sheet at 1:100: half the paper size
        let clip = v.area_copy(false).expect("a clip");
        assert_eq!(clip["px"], json!([100, 40]));
        v.area_clear();
        let key = v.sheet_key();
        v.store.calibrations.insert(key.clone(), cal100());
        let k_half = clip["ptPerPx"].as_f64().unwrap() * 0.5;
        // paste at the pointer on this sheet: the area clip is the newest copy and pastes as an image
        let before = v.store.markups.len();
        v.paste("pointer", Some([60.0, 40.0]));
        assert_eq!(v.store.markups.len(), before + 1);
        assert_eq!(v.tools.tool, "select");
        let m = v.tools.sel.first().and_then(|id| v.store.get(id)).cloned().expect("the pasted picture");
        assert_eq!(m.kind, "image");
        assert_eq!(m.img, clip["src"].as_str().unwrap());
        assert_eq!(m.label, t0("area.label"));
        assert_eq!(m.subject, type_subject("image"));
        let r = m.rect.expect("a rect");
        assert!((r[0] - (60.0 - 50.0 * k_half)).abs() < 1e-6, "{r:?}");
        assert!((r[1] - (40.0 - 20.0 * k_half)).abs() < 1e-6, "{r:?}");
        assert!((r[2] - (60.0 + 50.0 * k_half)).abs() < 1e-6, "{r:?}");
        assert!((r[3] - (40.0 + 20.0 * k_half)).abs() < 1e-6, "{r:?}");
        assert_eq!(v.store.undo_stack.last().map(|s| s.label.clone()), Some(t0("area.paste.undo")));
        let want = format!("{} {} {}", t0("area.paste.done"), t0("area.paste.real"), t0("area.paste.lineup"));
        assert_eq!(v.tools.message, want);
        // a second window with no copy of its own pastes the area from the shared store, on paper (no scale there)
        let mut v2 = view();
        v2.shared = Some(shared.clone());
        assert!(v2.area_clip.is_none());
        assert!(v2.has_clip());
        let from_shared = v2.current_area_clip().expect("the shared area clip");
        assert_eq!(from_shared["at"], clip["at"]);
        assert!(v2.paste_area(&from_shared, "pointer", Some([25.0, 25.0])));
        let m2 = v2.tools.sel.first().and_then(|id| v2.store.get(id)).cloned().expect("the pasted picture");
        let r2 = m2.rect.expect("a rect");
        let k = clip["ptPerPx"].as_f64().unwrap();
        assert!((r2[2] - r2[0] - 100.0 * k).abs() < 1e-6, "{r2:?}");
        assert!((r2[3] - r2[1] - 40.0 * k).abs() < 1e-6, "{r2:?}");
        assert!(v2.tools.message.contains(&t0("area.paste.paper")), "{}", v2.tools.message);
        // an overlay pastes with its strength in the picture's style
        v.area_clear();
        let k = v.sheet_key();
        v.tools.set_tool(&mut v.store, &k, "areacopy");
        v.area_sync();
        v.areacopy.opts.opacity = 0.35;
        v.area_down(a);
        v.area_move(b);
        v.area_up(b);
        let oc = v.area_copy(true).expect("an overlay clip");
        assert!(v.paste_area(&oc, "pointer", Some([30.0, 30.0])));
        let om = v.tools.sel.first().and_then(|id| v.store.get(id)).cloned().expect("the pasted overlay");
        assert_eq!(om.kind, "image");
        assert!((om.style.opacity - 0.35).abs() < 1e-9);
        assert_eq!(v.store.undo_stack.last().map(|s| s.label.clone()), Some(t0("area.paste.undo.overlay")));
        assert!(v.tools.message.starts_with(&t0("area.paste.done.overlay")));
        drop(mem);
    }

    #[test]
    fn paste_follows_the_newest_clip_and_has_clip_sees_the_area() {
        let mut v = view();
        let key = v.sheet_key();
        v.tools.set_tool(&mut v.store, &key, "select");
        v.area_sync();
        // an older markup clip and a newer area clip: the area pastes
        let mut g = Map::new();
        g.insert("type".into(), json!("rect"));
        g.insert("sheet".into(), json!(key));
        g.insert("rect".into(), json!([10.0, 10.0, 20.0, 20.0]));
        let m = cc_markup::model::make_markup(&mut v.store.env, &g);
        let _ = v.store.change("add", |tx| Ok(tx.add(m)?.id));
        v.tools.sel = v.store.markups.keys().cloned().collect();
        assert!(v.copy("copy"));
        let clip_ap = json!({
            "format": "cadcraft-area-clip", "v": 1, "app": "markupcraft", "source": "", "sheet": key,
            "at": "2099-01-01T00:00:00.000Z", "label": "Copied area",
            "src": "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
            "ptPerPx": 1.0, "real": null, "overlay": null, "shape": "rect"
        });
        v.area_clip = Some(cc_markup::areaclip::clean_area_clip(&clip_ap));
        assert!(!v.area_clip.as_ref().unwrap().is_null());
        let area = v.current_area_clip().expect("an area clip");
        assert_eq!(area["at"], json!("2099-01-01T00:00:00.000Z"));
        // the old markup clip is older, so paste chooses the area (an image markup, not a rect)
        let n0 = v.store.markups.len();
        v.paste("offset", None);
        assert_eq!(v.store.markups.len(), n0 + 1);
        let m = v.tools.sel.first().and_then(|id| v.store.get(id)).cloned().expect("pasted");
        assert_eq!(m.kind, "image");
        // has_clip: an area clip alone is a clip
        let mut w = view();
        assert!(!w.has_clip());
        w.area_clip = Some(cc_markup::areaclip::clean_area_clip(&clip_ap));
        assert!(w.has_clip());
    }
}
