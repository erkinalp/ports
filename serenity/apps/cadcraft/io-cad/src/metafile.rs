//! metafile.js — Windows metafiles drawn by CadCraft itself. What a Word, Excel or Visio object cached as its picture is
//! usually a metafile that DRAWS (lines, shapes, text, fills, now and then a bitmap). This reads [MS-WMF] (the 16-bit
//! metafile, with or without the "placeable" header) and [MS-EMF] (the enhanced one) into a list of plain items in the
//! picture's own pixels (y down): poly, text, grad, img. Input is untrusted: sizes, counts and offsets are checked.
//!
//! Function names are the JavaScript ones in snake_case: [`read_metafile`], [`metafile_parts`], [`metafile_font_family`].
//! Where the JavaScript's per-record `try` catches a read past the end of the file, the record is counted as damaged.
//!
//! Not ported: `paintMetafile` (it paints on a canvas context; a page does that, and the items it replays are what
//! [`read_metafile`] returns).
#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::collapsible_if,
    clippy::too_many_lines,
    clippy::too_many_arguments
)]

use crate::ole::{Bmp, bmp_from_parts, dib_to_bmp, f32_at, i16_at, i32_at, u8_at, u16_at, u32_at};
use std::collections::HashMap;
use std::sync::Arc;

const MAX_RECORDS: usize = 400_000;
const MAX_ITEMS: usize = 20_000;
const MAX_POINTS: usize = 50_000;
const MAX_BITMAPS: u32 = 24;
const MAX_BITMAP_BYTES: usize = 48_000_000;
const FLAT_STEPS: f64 = 16.0;

pub type Pt = [f64; 2];
/// The rectangles an item is clipped to: `[left, top, right, bottom]`.
pub type Clip = Arc<Vec<[f64; 4]>>;

/// The picture's own extent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pen {
    pub c: String,
    pub w: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemKind {
    /// `{ t: 'poly' }`
    Poly { pts: Vec<Pt>, rings: Vec<Vec<Pt>>, closed: bool, pen: Option<Pen>, fill: Option<String>, wind: bool },
    /// `{ t: 'text' }`: `x`, `y`, `em` = the baseline and the size; `rx`, `ry`, `va`, `size`, `font`, `adv` for a painter.
    Text {
        s: String,
        x: f64,
        y: f64,
        em: f64,
        ang: f64,
        c: String,
        ha: &'static str,
        bold: bool,
        italic: bool,
        rx: f64,
        ry: f64,
        va: &'static str,
        size: f64,
        cell: bool,
        font: Option<String>,
        ul: bool,
        so: bool,
        adv: f64,
        tclip: Option<[f64; 4]>,
    },
    /// `{ t: 'grad' }`: a rectangle shaded from `c0` to `c1`.
    Grad { x0: f64, y0: f64, x1: f64, y1: f64, c0: String, c1: String, vert: bool },
    /// `{ t: 'img' }`
    Img { x: f64, y: f64, w: f64, h: f64, flip_x: bool, flip_y: bool, bmp: Bmp },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    pub clip: Option<Clip>,
}

/// What `readMetafile` returns.
#[derive(Clone, Debug)]
pub struct Mf {
    /// "emf" or "wmf"
    pub kind: &'static str,
    pub rect: Rect,
    pub items: Vec<Item>,
    pub drawn: u32,
    /// Skipped record names with their counts, in the order first met.
    pub skipped: Vec<(String, u32)>,
    pub skipped_count: u32,
}

fn hex2(n: u32) -> String {
    format!("{:02x}", n & 255)
}
fn rgb(c: u32) -> String {
    format!("#{}{}{}", hex2(c), hex2(c >> 8), hex2(c >> 16))
}
fn stock_brush(n: u32) -> Option<Option<String>> {
    match n {
        0 => Some(Some("#ffffff".into())),
        1 => Some(Some("#c0c0c0".into())),
        2 => Some(Some("#808080".into())),
        3 => Some(Some("#404040".into())),
        4 => Some(Some("#000000".into())),
        5 => Some(None),
        _ => None,
    }
}
fn finite2(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite()
}

fn emf_name(t: u32) -> Option<&'static str> {
    Some(match t {
        2 => "PolyBezier",
        3 => "Polygon",
        4 => "Polyline",
        5 => "PolyBezierTo",
        6 => "PolylineTo",
        7 => "PolyPolyline",
        8 => "PolyPolygon",
        15 => "SetPixel",
        28 => "SetMetaRgn",
        29 => "ExcludeClipRect",
        30 => "IntersectClipRect",
        41 => "AngleArc",
        42 => "Ellipse",
        43 => "Rectangle",
        44 => "RoundRect",
        45 => "Arc",
        46 => "Chord",
        47 => "Pie",
        55 => "ArcTo",
        56 => "PolyDraw",
        62 => "FillPath",
        63 => "StrokeAndFillPath",
        64 => "StrokePath",
        65 => "FlattenPath",
        66 => "WidenPath",
        67 => "SelectClipPath",
        70 => "GdiComment",
        71 => "FillRgn",
        72 => "FrameRgn",
        73 => "InvertRgn",
        74 => "PaintRgn",
        75 => "ExtSelectClipRgn",
        76 => "BitBlt",
        77 => "StretchBlt",
        78 => "MaskBlt",
        79 => "PlgBlt",
        80 => "SetDIBitsToDevice",
        81 => "StretchDIBits",
        83 => "ExtTextOutA",
        84 => "ExtTextOutW",
        85 => "PolyBezier16",
        86 => "Polygon16",
        87 => "Polyline16",
        88 => "PolyBezierTo16",
        89 => "PolylineTo16",
        90 => "PolyPolyline16",
        91 => "PolyPolygon16",
        92 => "PolyDraw16",
        93 => "CreateMonoBrush",
        94 => "CreateDIBPatternBrush",
        96 => "PolyTextOutA",
        97 => "PolyTextOutW",
        108 => "SmallTextOut",
        114 => "AlphaBlend",
        116 => "TransparentBlt",
        118 => "GradientFill",
        _ => return None,
    })
}
fn wmf_name(f: u16) -> Option<&'static str> {
    Some(match f {
        0x0324 => "Polygon",
        0x0325 => "Polyline",
        0x0538 => "PolyPolygon",
        0x041b => "Rectangle",
        0x061c => "RoundRect",
        0x0418 => "Ellipse",
        0x0817 => "Arc",
        0x081a => "Pie",
        0x0830 => "Chord",
        0x0521 => "TextOut",
        0x0a32 => "ExtTextOut",
        0x0940 => "DibBitBlt",
        0x0b41 => "DibStretchBlt",
        0x0f43 => "StretchDib",
        0x0d33 => "SetDibToDev",
        0x0415 => "ExcludeClipRect",
        0x0416 => "IntersectClipRect",
        0x012c => "SelectClipRegion",
        0x0626 => "Escape",
        0x0142 => "DibCreatePatternBrush",
        0x01f9 => "CreatePatternBrush",
        0x0228 => "FillRegion",
        0x0419 => "FloodFill",
        0x0548 => "ExtFloodFill",
        0x041f => "SetPixel",
        0x012b => "PaintRegion",
        _ => return None,
    })
}

#[derive(Clone, Debug)]
struct PenState {
    c: String,
    w: f64,
    none: bool,
}
#[derive(Clone, Debug)]
struct Font {
    em: f64,
    ang: f64,
    bold: bool,
    italic: bool,
    raw: f64,
    cell: bool,
    name: String,
    ul: bool,
    so: bool,
}
impl Font {
    fn of(h: f64, ang: f64, bold: bool, italic: bool, name: String, ul: bool, so: bool) -> Font {
        let em = h.abs() * if h > 0.0 { 0.8 } else { 1.0 };
        Font {
            em: if em != 0.0 { em } else { 12.0 },
            ang,
            bold,
            italic,
            raw: if h.abs() != 0.0 { h.abs() } else { 12.0 },
            cell: h > 0.0,
            name,
            ul,
            so,
        }
    }
}
#[derive(Clone, Debug)]
enum BrushDef {
    Null,
    Color(String),
    Pattern,
}
#[derive(Clone, Debug)]
enum Obj {
    Pen(PenState),
    Brush(BrushDef),
    Font(Font),
    Other,
    Region,
}

#[derive(Clone, Debug)]
struct Dc {
    mode: u32,
    wo: Pt,
    we: Pt,
    vo: Pt,
    ve: Pt,
    we_set: bool,
    ve_set: bool,
    xf: [f64; 6],
    pen: PenState,
    brush: Option<String>,
    font: Font,
    tc: String,
    bc: String,
    bk: u32,
    align: u32,
    fill: u32,
    cp: Pt,
    arc_cw: bool,
    clip: Option<Clip>,
}
impl Dc {
    fn new() -> Dc {
        Dc {
            mode: 1,
            wo: [0.0, 0.0],
            we: [1.0, 1.0],
            vo: [0.0, 0.0],
            ve: [1.0, 1.0],
            we_set: false,
            ve_set: false,
            xf: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            pen: PenState { c: "#000000".into(), w: 1.0, none: false },
            brush: Some("#ffffff".into()),
            font: Font { em: 12.0, ang: 0.0, bold: false, italic: false, raw: 0.0, cell: false, name: String::new(), ul: false, so: false },
            tc: "#000000".into(),
            bc: "#ffffff".into(),
            bk: 2,
            align: 0,
            fill: 1,
            cp: [0.0, 0.0],
            arc_cw: false,
            clip: None,
        }
    }
}

struct PathRing {
    pts: Vec<Pt>,
    closed: bool,
}
#[derive(Default)]
struct Path {
    rings: Vec<PathRing>,
    cur: Option<Vec<Pt>>,
}
impl Path {
    fn close_last(&mut self) {
        if let Some(c) = self.cur.take() {
            if !c.is_empty() {
                self.rings.push(PathRing { pts: c, closed: true });
            }
        }
    }
    fn flush(&mut self) {
        if let Some(c) = self.cur.take() {
            if c.len() > 1 {
                self.rings.push(PathRing { pts: c, closed: false });
            }
        }
    }
}

/// Logical -> device scale of the current map mode (`k`, `ky`: device pixels per millimetre across and down).
fn scale_of(dc: &Dc, k: f64, ky: f64) -> Pt {
    let fixed = match dc.mode {
        2 => Some(0.1),
        3 => Some(0.01),
        4 => Some(0.254),
        5 => Some(0.0254),
        6 => Some(25.4 / 1440.0),
        _ => None,
    };
    if let Some(f) = fixed {
        return [f * k, -f * ky];
    }
    if dc.mode == 1 {
        return [1.0, 1.0];
    }
    let wx = if dc.we[0] != 0.0 { dc.we[0] } else { 1.0 };
    let wy = if dc.we[1] != 0.0 { dc.we[1] } else { 1.0 };
    let vx = if dc.ve_set { dc.ve[0] } else { wx.abs() };
    let vy = if dc.ve_set { dc.ve[1] } else { wy.abs() };
    [vx / wx, vy / wy]
}

struct Drawer {
    k: f64,
    ky: f64,
    items: Vec<Item>,
    skipped: Vec<(String, u32)>,
    objs: HashMap<u32, Obj>,
    stack: Vec<Dc>,
    dc: Dc,
    path: Option<Path>,
    bitmaps: u32,
    bitmap_bytes: usize,
    skipped_count: u32,
    drawn: u32,
    rect0: Option<Rect>,
}

struct TextOpts {
    rect: Option<[f64; 4]>,
    clip_rect: Option<[f64; 4]>,
    adv: f64,
}

fn js_trim_is_empty(s: &str) -> bool {
    s.chars().all(|c| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

impl Drawer {
    fn new(k: f64, ky: f64) -> Drawer {
        Drawer {
            k,
            ky,
            items: Vec::new(),
            skipped: Vec::new(),
            objs: HashMap::new(),
            stack: Vec::new(),
            dc: Dc::new(),
            path: None,
            bitmaps: 0,
            bitmap_bytes: 0,
            skipped_count: 0,
            drawn: 0,
            rect0: None,
        }
    }
    fn skip(&mut self, name: &str) {
        if let Some(e) = self.skipped.iter_mut().find(|(n, _)| n == name) {
            e.1 += 1;
        } else {
            self.skipped.push((name.to_string(), 1));
        }
        self.skipped_count += 1;
    }
    fn scale(&self) -> Pt {
        scale_of(&self.dc, self.k, self.ky)
    }
    fn dev(&self, x: f64, y: f64) -> Pt {
        let [sx, sy] = self.scale();
        let w = &self.dc.xf;
        let xx = w[0] * x + w[2] * y + w[4];
        let yy = w[1] * x + w[3] * y + w[5];
        [(xx - self.dc.wo[0]) * sx + self.dc.vo[0], (yy - self.dc.wo[1]) * sy + self.dc.vo[1]]
    }
    fn scale_y(&self) -> f64 {
        (self.scale()[1] * self.dc.xf[2].hypot(self.dc.xf[3])).abs()
    }
    fn note_rect(&mut self) {
        if self.rect0.is_some() || !self.dc.we_set {
            return;
        }
        let a = self.dev(self.dc.wo[0], self.dc.wo[1]);
        let b = self.dev(self.dc.wo[0] + self.dc.we[0], self.dc.wo[1] + self.dc.we[1]);
        self.rect0 = Some(Rect { x0: a[0].min(b[0]), y0: a[1].min(b[1]), x1: a[0].max(b[0]), y1: a[1].max(b[1]) });
    }
    fn push(&mut self, kind: ItemKind) {
        if self.items.len() >= MAX_ITEMS {
            self.skip("too many items");
            return;
        }
        let mut clip = None;
        if let Some(c) = &self.dc.clip {
            if c.is_empty() {
                return;
            }
            clip = Some(Arc::clone(c));
        }
        self.note_rect();
        self.items.push(Item { kind, clip });
        self.drawn += 1;
    }
    fn pen_of(&self) -> Option<Pen> {
        if self.dc.pen.none { None } else { Some(Pen { c: self.dc.pen.c.clone(), w: (self.dc.pen.w * self.scale()[0].abs()).max(0.0) }) }
    }
    fn box_of(&self, l: f64, t: f64, r: f64, b: f64) -> [f64; 4] {
        let p = self.dev(l, t);
        let q = self.dev(r, b);
        [p[0].min(q[0]), p[1].min(q[1]), p[0].max(q[0]), p[1].max(q[1])]
    }
    fn clip_rect(&mut self, l: f64, t: f64, r: f64, b: f64) {
        let bx = self.box_of(l, t, r, b);
        if !bx.iter().all(|v| v.is_finite()) {
            return;
        }
        let cut = |a: &[f64; 4], c: &[f64; 4]| -> Option<[f64; 4]> {
            let o = [a[0].max(c[0]), a[1].max(c[1]), a[2].min(c[2]), a[3].min(c[3])];
            (o[2] > o[0] && o[3] > o[1]).then_some(o)
        };
        let v: Vec<[f64; 4]> = match &self.dc.clip {
            Some(c) => c.iter().filter_map(|q| cut(q, &bx)).collect(),
            None => {
                if bx[2] > bx[0] && bx[3] > bx[1] {
                    vec![bx]
                } else {
                    vec![]
                }
            }
        };
        self.dc.clip = Some(Arc::new(v));
    }
    /// SelectClipRgn / ExtSelectClipRgn: `rects` in device units (None: no clip), `mode` 1 and, 5 copy (the others are not read).
    fn clip_region(&mut self, rects: Option<Vec<[f64; 4]>>, mode: u32) -> bool {
        let cut = |a: &[f64; 4], c: &[f64; 4]| -> Option<[f64; 4]> {
            let o = [a[0].max(c[0]), a[1].max(c[1]), a[2].min(c[2]), a[3].min(c[3])];
            (o[2] > o[0] && o[3] > o[1]).then_some(o)
        };
        if mode == 5 {
            self.dc.clip = rects.map(|r| Arc::new(r.into_iter().take(256).collect()));
            return true;
        }
        if mode == 1 {
            if let Some(r) = rects {
                let v: Vec<[f64; 4]> = match &self.dc.clip {
                    Some(c) => c.iter().flat_map(|q| r.iter().filter_map(move |z| cut(q, z))).take(256).collect(),
                    None => r.into_iter().take(256).collect(),
                };
                self.dc.clip = Some(Arc::new(v));
                return true;
            }
        }
        false
    }
    fn shape(&mut self, pts: &[Pt], closed: bool, fill: bool, stroke: bool) {
        if pts.len() < 2 || pts.len() > MAX_POINTS {
            return;
        }
        let dv: Vec<Pt> = pts.iter().map(|p| self.dev(p[0], p[1])).collect();
        if !dv.iter().all(|p| finite2(p[0], p[1])) {
            return;
        }
        let kind = ItemKind::Poly {
            pts: dv,
            rings: vec![],
            closed,
            pen: if stroke { self.pen_of() } else { None },
            fill: if fill && closed { self.dc.brush.clone() } else { None },
            wind: self.dc.fill == 2,
        };
        self.push(kind);
    }
    fn gradient(&mut self, l: f64, t: f64, r: f64, b: f64, c0: &str, c1: &str, vert: bool) {
        let bx = self.box_of(l, t, r, b);
        if !bx.iter().all(|v| v.is_finite()) || !(bx[2] > bx[0]) || !(bx[3] > bx[1]) {
            return;
        }
        let (a, c) = (self.dev(l, t), self.dev(r, b));
        let flip = if vert { a[1] > c[1] } else { a[0] > c[0] };
        let (x, y) = if flip { (c1, c0) } else { (c0, c1) };
        self.push(ItemKind::Grad { x0: bx[0], y0: bx[1], x1: bx[2], y1: bx[3], c0: x.to_string(), c1: y.to_string(), vert });
    }
    /// Several rings filled together (a poly-polygon), each also stroked.
    fn rings(&mut self, list: &[Vec<Pt>], closed: bool) {
        let dvp: Vec<Vec<Pt>> = list
            .iter()
            .filter(|r| r.len() > 1 && r.len() <= MAX_POINTS)
            .map(|r| r.iter().map(|p| self.dev(p[0], p[1])).collect::<Vec<_>>())
            .filter(|r| r.iter().all(|q| finite2(q[0], q[1])))
            .collect();
        if dvp.is_empty() {
            return;
        }
        if !closed || dvp.len() == 1 {
            for r in dvp {
                let kind = ItemKind::Poly {
                    pts: r,
                    rings: vec![],
                    closed,
                    pen: self.pen_of(),
                    fill: if closed { self.dc.brush.clone() } else { None },
                    wind: false,
                };
                self.push(kind);
            }
            return;
        }
        let mut it = dvp.into_iter();
        let first = it.next().unwrap_or_default();
        let kind =
            ItemKind::Poly { pts: first, rings: it.collect(), closed: true, pen: self.pen_of(), fill: self.dc.brush.clone(), wind: false };
        self.push(kind);
    }
    fn bezier(start: Pt, pts: &[Pt]) -> Vec<Pt> {
        let mut out = vec![start];
        let mut i = 0;
        while i + 2 < pts.len() {
            let (Some(&p0), Some(&c1), Some(&c2), Some(&p3)) = (out.last(), pts.get(i), pts.get(i + 1), pts.get(i + 2)) else { break };
            let mut s = 1.0;
            while s <= FLAT_STEPS {
                let t = s / FLAT_STEPS;
                let u = 1.0 - t;
                out.push([
                    u * u * u * p0[0] + 3.0 * u * u * t * c1[0] + 3.0 * u * t * t * c2[0] + t * t * t * p3[0],
                    u * u * u * p0[1] + 3.0 * u * u * t * c1[1] + 3.0 * u * t * t * c2[1] + t * t * t * p3[1],
                ]);
                s += 1.0;
            }
            i += 3;
        }
        out
    }
    fn ellipse_pts(l: f64, t: f64, r: f64, b: f64, a0: f64, a1: f64) -> (Vec<Pt>, f64, f64) {
        let (cx, cy, rx, ry) = ((l + r) / 2.0, (t + b) / 2.0, (r - l).abs() / 2.0, (b - t).abs() / 2.0);
        let mut sweep = a1 - a0;
        if sweep <= 0.0 {
            sweep += std::f64::consts::TAU;
        }
        let nf = (FLAT_STEPS * 4.0 * sweep / std::f64::consts::TAU).ceil();
        if nf.is_nan() {
            return (vec![], cx, cy);
        }
        let n = nf.max(4.0) as usize;
        let o = (0..=n).map(|i| {
            let a = a0 + sweep * i as f64 / n as f64;
            [cx + rx * a.cos(), cy - ry * a.sin()]
        });
        (o.collect(), cx, cy)
    }
    fn ellipse_full(l: f64, t: f64, r: f64, b: f64) -> (Vec<Pt>, f64, f64) {
        Self::ellipse_pts(l, t, r, b, 0.0, std::f64::consts::TAU)
    }
    fn angle_to(l: f64, t: f64, r: f64, b: f64, x: f64, y: f64) -> f64 {
        let (cx, cy) = ((l + r) / 2.0, (t + b) / 2.0);
        let nz = |v: f64| if v != 0.0 { v } else { 1.0 };
        let (rx, ry) = (nz((r - l).abs() / 2.0), nz((b - t).abs() / 2.0));
        (-(y - cy) / ry).atan2((x - cx) / rx)
    }
    fn round_rect(l: f64, t: f64, r: f64, b: f64, cw: f64, ch: f64) -> Vec<Pt> {
        let rx = (cw.abs() / 2.0).min((r - l).abs() / 2.0);
        let ry = (ch.abs() / 2.0).min((b - t).abs() / 2.0);
        let (x0, x1, y0, y1) = (l.min(r), l.max(r), t.min(b), t.max(b));
        let mut o = Vec::new();
        let mut arc = |cx: f64, cy: f64, a: f64| {
            for i in 0..=6 {
                let q = a + std::f64::consts::FRAC_PI_2 * f64::from(i) / 6.0;
                o.push([cx + rx * q.cos(), cy - ry * q.sin()]);
            }
        };
        arc(x1 - rx, y0 + ry, 0.0);
        arc(x0 + rx, y0 + ry, std::f64::consts::FRAC_PI_2);
        arc(x0 + rx, y1 - ry, std::f64::consts::PI);
        arc(x1 - rx, y1 - ry, std::f64::consts::PI * 1.5);
        o
    }
    fn arc_shape(&mut self, kind: &str, l: f64, t: f64, r: f64, b: f64, sx: f64, sy: f64, ex: f64, ey: f64) {
        let mut a0 = Self::angle_to(l, t, r, b, sx, sy);
        let mut a1 = Self::angle_to(l, t, r, b, ex, ey);
        if self.dc.arc_cw {
            std::mem::swap(&mut a0, &mut a1);
        }
        let (pts, cx, cy) = Self::ellipse_pts(l, t, r, b, a0, a1);
        match kind {
            "arc" => self.shape(&pts, false, false, true),
            "chord" => self.shape(&pts, true, true, true),
            _ => {
                let mut v = vec![[cx, cy]];
                v.extend(pts);
                self.shape(&v, true, true, true);
            }
        }
    }
    fn text(&mut self, s: &str, x: f64, y: f64, o: &TextOpts) {
        let s = s.split('\0').next().unwrap_or("");
        if js_trim_is_empty(s) {
            return;
        }
        let f = self.dc.font.clone();
        let em = f.em * self.scale_y();
        let al = self.dc.align;
        if !(em > 0.0) || !em.is_finite() {
            return;
        }
        let [dx, dy] = self.dev(x, y);
        let ang = f.ang;
        let v = al & 24;
        let down = if v == 24 {
            0.0
        } else if v == 8 {
            -0.21 * em
        } else {
            0.9 * em
        };
        let (bx, by) = (dx + ang.sin() * down, dy + ang.cos() * down);
        if let (Some([l, t, r, b]), 2) = (o.rect, self.dc.bk) {
            let p = [self.dev(l, t), self.dev(r, t), self.dev(r, b), self.dev(l, b)];
            if p.iter().all(|q| finite2(q[0], q[1])) {
                let kind =
                    ItemKind::Poly { pts: p.to_vec(), rings: vec![], closed: true, pen: None, fill: Some(self.dc.bc.clone()), wind: false };
                self.push(kind);
            }
        }
        let sxy = self.scale();
        let kx = (sxy[0] * self.dc.xf[0].hypot(self.dc.xf[1])).abs();
        let raw = (if f.raw != 0.0 { f.raw } else { f.em }) * self.scale_y();
        let adv = if o.adv > 0.0 && (o.adv * kx).is_finite() { o.adv * kx } else { 0.0 };
        let mut tclip = None;
        if let Some([l, t, r, b]) = o.clip_rect {
            let bb = self.box_of(l, t, r, b);
            if bb.iter().all(|v| v.is_finite()) && bb[2] > bb[0] && bb[3] > bb[1] {
                tclip = Some(bb);
            }
        }
        let kind = ItemKind::Text {
            s: s.to_string(),
            x: bx,
            y: by,
            em,
            ang,
            c: self.dc.tc.clone(),
            ha: if al & 6 == 6 {
                "center"
            } else if al & 6 == 2 {
                "right"
            } else {
                "left"
            },
            bold: f.bold,
            italic: f.italic,
            rx: dx,
            ry: dy,
            va: if v == 24 {
                "base"
            } else if v == 8 {
                "bottom"
            } else {
                "top"
            },
            size: raw,
            cell: f.cell,
            font: if f.name.is_empty() { None } else { Some(f.name.clone()) },
            ul: f.ul,
            so: f.so,
            adv,
            tclip,
        };
        self.push(kind);
    }
    fn image(&mut self, info: Option<Bmp>, dx: f64, dy: f64, dw: f64, dh: f64) {
        let Some(info) = info.filter(|_| self.bitmaps < MAX_BITMAPS) else {
            self.skip("bitmap (too many)");
            return;
        };
        self.bitmap_bytes += info.bytes.len();
        if self.bitmap_bytes > MAX_BITMAP_BYTES {
            self.skip("bitmap (too big)");
            return;
        }
        self.bitmaps += 1;
        let a = self.dev(dx, dy);
        let b = self.dev(dx + dw, dy + dh);
        if ![a[0], a[1], b[0], b[1]].iter().all(|v| v.is_finite()) {
            return;
        }
        self.push(ItemKind::Img {
            x: a[0].min(b[0]),
            y: a[1].min(b[1]),
            w: (b[0] - a[0]).abs(),
            h: (b[1] - a[1]).abs(),
            flip_x: b[0] < a[0],
            flip_y: b[1] < a[1],
            bmp: info,
        });
    }
    fn save(&mut self) {
        self.stack.push(self.dc.clone());
    }
    fn restore(&mut self, n: i64) {
        let mut c: i64 = if n < 0 { -n } else { 1 };
        if n > 0 {
            c = self.stack.len() as i64 - n + 1;
        }
        while c > 0 && !self.stack.is_empty() {
            c -= 1;
            if let Some(d) = self.stack.pop() {
                self.dc = d;
            }
        }
    }
}

struct Raw {
    items: Vec<Item>,
    skipped: Vec<(String, u32)>,
    skipped_count: u32,
    drawn: u32,
    rect0: Option<Rect>,
}
impl Drawer {
    fn result(self) -> Raw {
        Raw { items: self.items, skipped: self.skipped, skipped_count: self.skipped_count, drawn: self.drawn, rect0: self.rect0 }
    }
}

fn nz1(v: i32) -> f64 {
    if v != 0 { f64::from(v) } else { 1.0 }
}
fn pts32(b: &[u8], p: usize, n: usize) -> Option<Vec<Pt>> {
    if p.checked_add(n.checked_mul(8)?)? > b.len() {
        return None;
    }
    (0..n).map(|i| Some([f64::from(i32_at(b, p + 8 * i)?), f64::from(i32_at(b, p + 8 * i + 4)?)])).collect()
}
fn pts16(b: &[u8], p: usize, n: usize) -> Option<Vec<Pt>> {
    if p.checked_add(n.checked_mul(4)?)? > b.len() {
        return None;
    }
    (0..n).map(|i| Some([f64::from(i16_at(b, p + 4 * i)?), f64::from(i16_at(b, p + 4 * i + 2)?)])).collect()
}
fn decode(label: &str, bytes: &[u8]) -> String {
    let enc = if label == "utf-16le" { encoding_rs::UTF_16LE } else { encoding_rs::WINDOWS_1252 };
    let (t, _) = enc.decode_without_bom_handling(bytes);
    t.strip_prefix('\u{feff}').map_or_else(|| t.to_string(), str::to_string)
}
fn mul6(a: &[f64; 6], c: &[f64; 6]) -> [f64; 6] {
    [
        a[0] * c[0] + a[1] * c[2],
        a[0] * c[1] + a[1] * c[3],
        a[2] * c[0] + a[3] * c[2],
        a[2] * c[1] + a[3] * c[3],
        a[4] * c[0] + a[5] * c[2] + c[4],
        a[4] * c[1] + a[5] * c[3] + c[5],
    ]
}

// ------------------------------------------------------------------------------------------------------------- EMF

struct EmfText {
    s: String,
    x: f64,
    y: f64,
    opt: u32,
    rect: [f64; 4],
    adv: f64,
}

fn wide_text(b: &[u8], p: usize, size: usize, wide: bool) -> Option<Option<EmfText>> {
    let n = u32_at(b, p + 44)? as usize;
    let off = u32_at(b, p + 48)? as usize;
    let opt = u32_at(b, p + 52)?;
    let off_dx = u32_at(b, p + 72)? as usize;
    let len = if wide { n * 2 } else { n };
    if n > 20000 || off < 8 || off + len > size {
        return Some(None);
    }
    let a = (p + off).min(b.len());
    let bytes = b.get(a..(p + off + len).min(b.len())).unwrap_or(&[]);
    let s = decode(if wide { "utf-16le" } else { "windows-1252" }, bytes);
    let mut adv = 0.0;
    let step = if opt & 0x2000 != 0 { 8 } else { 4 };
    if off_dx >= 76 && off_dx + step * n <= size {
        for i in 0..n {
            adv += f64::from(i32_at(b, p + off_dx + step * i)?);
        }
    }
    let rect = [f64::from(i32_at(b, p + 56)?), f64::from(i32_at(b, p + 60)?), f64::from(i32_at(b, p + 64)?), f64::from(i32_at(b, p + 68)?)];
    Some(Some(EmfText {
        s,
        x: f64::from(i32_at(b, p + 36)?),
        y: f64::from(i32_at(b, p + 40)?),
        opt,
        rect,
        adv: if adv > 0.0 { adv } else { 0.0 },
    }))
}

fn dib_at(b: &[u8], p: usize, off_bmi: u32, cb_bmi: u32, off_bits: u32, cb_bits: u32, size: usize) -> Option<Bmp> {
    let (ob, cb, of, cf) = (off_bmi as usize, cb_bmi as usize, off_bits as usize, cb_bits as usize);
    if cb == 0 || cf == 0 || ob + cb > size || of + cf > size {
        return None;
    }
    bmp_from_parts(b.get(p + ob..p + ob + cb)?, b.get(p + of..p + of + cf)?)
}

fn emf_record(d: &mut Drawer, b: &[u8], p: usize, size: usize, typ: u32, ended: &mut bool) -> Option<()> {
    let i32v = |o: usize| i32_at(b, o).map(f64::from);
    let u32v = |o: usize| u32_at(b, o);
    match typ {
        1 => {}
        14 => *ended = true,
        9 => {
            d.dc.we = [nz1(i32_at(b, p + 8)?), nz1(i32_at(b, p + 12)?)];
            d.dc.we_set = true;
        }
        10 => d.dc.wo = [i32v(p + 8)?, i32v(p + 12)?],
        11 => {
            d.dc.ve = [nz1(i32_at(b, p + 8)?), nz1(i32_at(b, p + 12)?)];
            d.dc.ve_set = true;
        }
        12 => d.dc.vo = [i32v(p + 8)?, i32v(p + 12)?],
        17 => d.dc.mode = u32v(p + 8)?,
        18 => d.dc.bk = u32v(p + 8)?,
        19 => d.dc.fill = u32v(p + 8)?,
        22 => d.dc.align = u32v(p + 8)?,
        24 => d.dc.tc = rgb(u32v(p + 8)?),
        25 => d.dc.bc = rgb(u32v(p + 8)?),
        57 => d.dc.arc_cw = u32v(p + 8)? == 2,
        27 => {
            d.dc.cp = [i32v(p + 8)?, i32v(p + 12)?];
            if let Some(pa) = d.path.as_mut() {
                pa.flush();
            }
        }
        33 => d.save(),
        34 => d.restore(i64::from(i32_at(b, p + 8)?)),
        35 => {
            if size >= 32 {
                let mut x = [0.0; 6];
                for (i, v) in x.iter_mut().enumerate() {
                    *v = f64::from(f32_at(b, p + 8 + 4 * i)?);
                }
                d.dc.xf = x;
            }
        }
        36 => {
            let mut m = [0.0; 6];
            for (i, v) in m.iter_mut().enumerate() {
                *v = f64::from(f32_at(b, p + 8 + 4 * i)?);
            }
            let mode = u32v(p + 32)?;
            let o = d.dc.xf;
            match mode {
                1 => d.dc.xf = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                2 => d.dc.xf = mul6(&m, &o),
                3 => d.dc.xf = mul6(&o, &m),
                4 => d.dc.xf = m,
                _ => {}
            }
        }
        38 => {
            let ih = u32v(p + 8)?;
            let style = u32v(p + 12)? & 15;
            d.objs.insert(ih, Obj::Pen(PenState { c: rgb(u32v(p + 24)?), w: i32v(p + 16)?.abs(), none: style == 5 }));
        }
        95 => {
            let ih = u32v(p + 8)?;
            let style = u32v(p + 28)? & 15;
            d.objs.insert(ih, Obj::Pen(PenState { c: rgb(u32v(p + 40)?), w: f64::from(u32v(p + 32)?), none: style == 5 }));
        }
        39 => {
            let ih = u32v(p + 8)?;
            let style = u32v(p + 12)?;
            let c = rgb(u32v(p + 16)?);
            d.objs.insert(
                ih,
                Obj::Brush(if style == 1 {
                    BrushDef::Null
                } else if style == 0 || style == 2 {
                    BrushDef::Color(c)
                } else {
                    BrushDef::Pattern
                }),
            );
        }
        82 => {
            let ih = u32v(p + 8)?;
            if size >= 12 + 28 + 64 {
                let q = p + 12;
                let h = i32v(q)?;
                let esc = i32v(q + 8)?;
                let weight = i32_at(b, q + 16)?;
                let mut name: Vec<u16> = Vec::new();
                let mut i = 0;
                while i < 32 && q + 28 + 2 * i + 2 <= b.len() {
                    let c = u16_at(b, q + 28 + 2 * i)?;
                    if c == 0 {
                        break;
                    }
                    name.push(c);
                    i += 1;
                }
                let f = Font::of(
                    h,
                    esc / 10.0 * std::f64::consts::PI / 180.0,
                    weight >= 600,
                    u8_at(b, q + 20).is_some_and(|v| v != 0),
                    String::from_utf16_lossy(&name),
                    u8_at(b, q + 21).is_some_and(|v| v != 0),
                    u8_at(b, q + 22).is_some_and(|v| v != 0),
                );
                d.objs.insert(ih, Obj::Font(f));
            }
        }
        37 => {
            let h = u32v(p + 8)?;
            if h & 0x8000_0000 != 0 {
                let s = h & 0x7fff_ffff;
                if s <= 5 {
                    d.dc.brush = stock_brush(s).flatten();
                } else {
                    match s {
                        6 => d.dc.pen = PenState { c: "#ffffff".into(), w: 0.0, none: false },
                        7 => d.dc.pen = PenState { c: "#000000".into(), w: 0.0, none: false },
                        8 => d.dc.pen = PenState { c: "#000000".into(), w: 0.0, none: true },
                        _ => {}
                    }
                }
            } else {
                match d.objs.get(&h).cloned() {
                    Some(Obj::Pen(pn)) => d.dc.pen = pn,
                    Some(Obj::Brush(BrushDef::Null)) => d.dc.brush = None,
                    Some(Obj::Brush(BrushDef::Color(c))) => d.dc.brush = Some(c),
                    Some(Obj::Brush(BrushDef::Pattern)) => {
                        d.skip("patterned brush");
                        d.dc.brush = None;
                    }
                    Some(Obj::Font(f)) => d.dc.font = f,
                    _ => {}
                }
            }
        }
        40 => {
            d.objs.remove(&u32v(p + 8)?);
        }
        54 => {
            let to = [i32v(p + 8)?, i32v(p + 12)?];
            let cp = d.dc.cp;
            if let Some(pa) = d.path.as_mut() {
                pa.cur.get_or_insert_with(|| vec![cp]).push(to);
            } else {
                d.shape(&[cp, to], false, false, true);
            }
            d.dc.cp = to;
        }
        6 | 89 => {
            let cnt = u32v(p + 24)? as usize;
            let w = typ == 6;
            let pts = if w { pts32(b, p + 28, cnt)? } else { pts16(b, p + 28, cnt)? };
            if 28 + cnt * if w { 8 } else { 4 } > size {
                return Some(());
            }
            let cp = d.dc.cp;
            if let Some(pa) = d.path.as_mut() {
                pa.cur.get_or_insert_with(|| vec![cp]).extend(pts.iter().copied());
            } else {
                let mut v = vec![cp];
                v.extend(pts.iter().copied());
                d.shape(&v, false, false, true);
            }
            if let Some(l) = pts.last() {
                d.dc.cp = *l;
            }
        }
        4 | 87 | 3 | 86 | 2 | 85 => {
            let w = typ == 4 || typ == 3 || typ == 2;
            let cnt = u32v(p + 24)? as usize;
            if 28 + cnt * if w { 8 } else { 4 } > size {
                return Some(());
            }
            let pts = if w { pts32(b, p + 28, cnt)? } else { pts16(b, p + 28, cnt)? };
            let kind = if typ == 4 || typ == 87 {
                0
            } else if typ == 3 || typ == 86 {
                1
            } else {
                2
            };
            if let Some(pa) = d.path.as_mut() {
                let c = pa.cur.get_or_insert_with(Vec::new);
                if kind == 2 {
                    if let Some((f, rest)) = pts.split_first() {
                        c.extend(Drawer::bezier(*f, rest));
                    }
                } else {
                    c.extend(pts.iter().copied());
                }
                if kind == 1 {
                    pa.close_last();
                }
            } else if kind == 0 {
                d.shape(&pts, false, false, true);
            } else if kind == 1 {
                d.shape(&pts, true, true, true);
            } else if let Some((f, rest)) = pts.split_first() {
                let v = Drawer::bezier(*f, rest);
                d.shape(&v, false, false, true);
            }
        }
        5 | 88 => {
            let cnt = u32v(p + 24)? as usize;
            let w = typ == 5;
            if 28 + cnt * if w { 8 } else { 4 } > size {
                return Some(());
            }
            let pts = if w { pts32(b, p + 28, cnt)? } else { pts16(b, p + 28, cnt)? };
            let cp = d.dc.cp;
            let c = Drawer::bezier(cp, &pts);
            if let Some(pa) = d.path.as_mut() {
                pa.cur.get_or_insert_with(|| vec![cp]).extend(c.iter().skip(1).copied());
            } else {
                d.shape(&c, false, false, true);
            }
            if let Some(l) = pts.last() {
                d.dc.cp = *l;
            }
        }
        7 | 90 | 8 | 91 => {
            let w = typ == 7 || typ == 8;
            let closed = typ == 8 || typ == 91;
            let np = u32v(p + 24)? as usize;
            let tot = u32v(p + 28)? as usize;
            if np > 20000 || tot > MAX_POINTS || 32 + np * 4 + tot * if w { 8 } else { 4 } > size {
                return Some(());
            }
            let pts = if w { pts32(b, p + 32 + np * 4, tot)? } else { pts16(b, p + 32 + np * 4, tot)? };
            let mut at = 0usize;
            let mut rings: Vec<Vec<Pt>> = Vec::new();
            for i in 0..np {
                let c = u32v(p + 32 + 4 * i)? as usize;
                let s = at.min(pts.len());
                let e = at.saturating_add(c).min(pts.len());
                rings.push(pts.get(s..e).unwrap_or(&[]).to_vec());
                at = at.saturating_add(c);
            }
            if let Some(pa) = d.path.as_mut() {
                for r in rings {
                    pa.rings.push(PathRing { pts: r, closed });
                }
            } else {
                d.rings(&rings, closed);
            }
        }
        42..=47 => {
            let (l, t, r, bt) = (i32v(p + 8)?, i32v(p + 12)?, i32v(p + 16)?, i32v(p + 20)?);
            let mut closed = true;
            let mut fill = true;
            let pts: Vec<Pt> = match typ {
                43 => vec![[l, t], [r, t], [r, bt], [l, bt]],
                42 => {
                    let mut v = Drawer::ellipse_full(l, t, r, bt).0;
                    v.pop();
                    v
                }
                44 => Drawer::round_rect(l, t, r, bt, i32v(p + 24)?, i32v(p + 28)?),
                _ => {
                    let a0 = Drawer::angle_to(l, t, r, bt, i32v(p + 24)?, i32v(p + 28)?);
                    let a1 = Drawer::angle_to(l, t, r, bt, i32v(p + 32)?, i32v(p + 36)?);
                    let cw = d.dc.arc_cw;
                    let (e, cx, cy) = Drawer::ellipse_pts(l, t, r, bt, if cw { a1 } else { a0 }, if cw { a0 } else { a1 });
                    closed = typ != 45;
                    fill = typ != 45;
                    if typ == 47 {
                        let mut v = vec![[cx, cy]];
                        v.extend(e);
                        v
                    } else {
                        e
                    }
                }
            };
            if let Some(pa) = d.path.as_mut() {
                pa.cur.get_or_insert_with(Vec::new).extend(pts);
                if closed {
                    pa.close_last();
                }
            } else {
                d.shape(&pts, closed, fill, true);
            }
        }
        59 => d.path = Some(Path::default()),
        61 => {
            if let Some(pa) = d.path.as_mut() {
                pa.close_last();
            }
        }
        60 => {
            if let Some(pa) = d.path.as_mut() {
                pa.flush();
            }
        }
        62..=64 => {
            if let Some(mut pa) = d.path.take() {
                pa.flush();
                for r in &pa.rings {
                    if r.pts.len() > 1 {
                        d.shape(&r.pts, r.closed || typ == 62, typ != 64, typ != 62);
                    }
                }
            }
        }
        68 => d.path = None,
        83 | 84 => {
            if let Some(t) = wide_text(b, p, size, typ == 84)? {
                let rf = if d.dc.align & 1 != 0 { d.dc.cp } else { [t.x, t.y] };
                let o = TextOpts { rect: (t.opt & 2 != 0).then_some(t.rect), clip_rect: (t.opt & 4 != 0).then_some(t.rect), adv: t.adv };
                d.text(&t.s, rf[0], rf[1], &o);
            }
        }
        30 => {
            if size >= 24 {
                d.clip_rect(i32v(p + 8)?, i32v(p + 12)?, i32v(p + 16)?, i32v(p + 20)?);
            }
        }
        75 => {
            let cb = u32v(p + 8)? as usize;
            let mode = u32v(p + 12)?;
            let mut rects: Option<Vec<[f64; 4]>> = None;
            if cb >= 32 && 16 + cb <= size {
                let n = u32v(p + 16 + 8)? as usize;
                let at = p + 16 + u32v(p + 16)? as usize;
                if u32v(p + 16 + 4)? != 1 || n > 4096 || at + 16 * n > p + size {
                    d.skip("ExtSelectClipRgn (clipping)");
                    return Some(());
                }
                let mut v = Vec::new();
                for i in 0..n {
                    let q = at + 16 * i;
                    let r4 = [i32v(q)?, i32v(q + 4)?, i32v(q + 8)?, i32v(q + 12)?];
                    if r4[2] > r4[0] && r4[3] > r4[1] {
                        v.push(r4);
                    }
                }
                rects = Some(v);
            }
            if !d.clip_region(rects, mode) {
                d.skip("ExtSelectClipRgn (clipping)");
            }
        }
        118 => {
            let nv = u32v(p + 24)? as usize;
            let nt = u32v(p + 28)? as usize;
            let mode = u32v(p + 32)?;
            if mode > 1 || nv > 4096 || nt > 4096 || 36 + 16 * nv + 8 * nt > size {
                d.skip("GradientFill");
                return Some(());
            }
            let vtx = |i: usize| -> Option<(f64, f64, String)> {
                let q = p + 36 + 16 * i;
                Some((
                    i32v(q)?,
                    i32v(q + 4)?,
                    format!(
                        "#{}{}{}",
                        hex2(u32::from(u16_at(b, q + 8)? >> 8)),
                        hex2(u32::from(u16_at(b, q + 10)? >> 8)),
                        hex2(u32::from(u16_at(b, q + 12)? >> 8))
                    ),
                ))
            };
            for i in 0..nt {
                let q = p + 36 + 16 * nv + 8 * i;
                let (ia, ib) = (u32v(q)? as usize, u32v(q + 4)? as usize);
                if ia >= nv || ib >= nv {
                    continue;
                }
                let (a, c) = (vtx(ia)?, vtx(ib)?);
                d.gradient(a.0, a.1, c.0, c.1, &a.2, &c.2, mode == 1);
            }
        }
        108 => {
            let (x, y) = (i32v(p + 8)?, i32v(p + 12)?);
            let cc = u32v(p + 16)? as usize;
            let fu = u32v(p + 20)?;
            let at = if fu & 0x100 != 0 { 36 } else { 52 };
            let small = fu & 0x200 != 0;
            let n = cc * if small { 1 } else { 2 };
            if cc > 20000 || at + n > size {
                return Some(());
            }
            let bytes = b.get(p + at..p + at + n)?;
            let s = decode(if small { "windows-1252" } else { "utf-16le" }, bytes);
            d.text(&s, x, y, &TextOpts { rect: None, clip_rect: None, adv: 0.0 });
        }
        81 | 80 => {
            if size < 80 {
                return Some(());
            }
            let bmp = dib_at(b, p, u32v(p + 48)?, u32v(p + 52)?, u32v(p + 56)?, u32v(p + 60)?, size);
            if typ == 81 {
                d.image(bmp, i32v(p + 24)?, i32v(p + 28)?, i32v(p + 72)?, i32v(p + 76)?);
            } else {
                d.image(bmp, i32v(p + 24)?, i32v(p + 28)?, i32v(p + 40)?, i32v(p + 44)?);
            }
        }
        76 | 77 => {
            if size < 100 {
                return Some(());
            }
            let bmp = dib_at(b, p, u32v(p + 84)?, u32v(p + 88)?, u32v(p + 92)?, u32v(p + 96)?, size);
            if bmp.is_some() {
                d.image(bmp, i32v(p + 24)?, i32v(p + 28)?, i32v(p + 32)?, i32v(p + 36)?);
            } else if u32v(p + 40)? == 0x00f0_0021 && d.dc.brush.is_some() {
                let (x, y, w, h) = (i32v(p + 24)?, i32v(p + 28)?, i32v(p + 32)?, i32v(p + 36)?);
                d.shape(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], true, true, false);
            } else {
                d.skip(&format!("{} without a bitmap", emf_name(typ).unwrap_or("")));
            }
        }
        13 | 20 | 21 | 48 | 58 | 98 | 115 | 70 | 31 | 32 | 29 | 67 | 28 | 100..=107 | 109..=113 | 119..=122 => {
            if [29, 67, 28].contains(&typ) {
                d.skip(&format!("{} (clipping)", emf_name(typ).unwrap_or("")));
            }
        }
        _ => {
            let n = emf_name(typ).map_or_else(|| format!("record {typ}"), str::to_string);
            d.skip(&n);
        }
    }
    Some(())
}

struct Read {
    kind: &'static str,
    raw: Raw,
    rect: Option<Rect>,
}

/// [MS-EMF] -> items.
fn read_emf(b: &[u8]) -> Option<Read> {
    if b.len() < 88 || u32_at(b, 0)? != 1 || u32_at(b, 40)? != 0x464d_4520 {
        return None;
    }
    let (dev_w, dev_h, mm_w, mm_h) = (i32_at(b, 72)?, i32_at(b, 76)?, i32_at(b, 80)?, i32_at(b, 84)?);
    let k = if dev_w > 0 && mm_w > 0 { f64::from(dev_w) / f64::from(mm_w) } else { 3.7795 };
    let ky = if dev_h > 0 && mm_h > 0 { f64::from(dev_h) / f64::from(mm_h) } else { k };
    let frame = [i32_at(b, 24)?, i32_at(b, 28)?, i32_at(b, 32)?, i32_at(b, 36)?];
    let bounds = [i32_at(b, 8)?, i32_at(b, 12)?, i32_at(b, 16)?, i32_at(b, 20)?];
    let mut d = Drawer::new(k, ky);
    let (mut p, mut n, mut ended) = (0usize, 0usize, false);
    while p + 8 <= b.len() && n < MAX_RECORDS {
        n += 1;
        let typ = u32_at(b, p)?;
        let size = u32_at(b, p + 4)? as usize;
        if size < 8 || !size.is_multiple_of(4) || p + size > b.len() {
            return None;
        }
        if emf_record(&mut d, b, p, size, typ, &mut ended).is_none() {
            d.skip(&format!("damaged record {typ}"));
        }
        p += size;
        if ended {
            break;
        }
    }
    if !ended {
        return None;
    }
    let raw = d.result();
    let fx = |v: i32| f64::from(v) / 100.0 * k;
    let fy = |v: i32| f64::from(v) / 100.0 * ky;
    let mut rect = None;
    if frame[2] > frame[0] && frame[3] > frame[1] {
        rect = Some(Rect { x0: fx(frame[0]), y0: fy(frame[1]), x1: fx(frame[2]), y1: fy(frame[3]) });
    } else if bounds[2] > bounds[0] && bounds[3] > bounds[1] {
        rect = Some(Rect {
            x0: f64::from(bounds[0]),
            y0: f64::from(bounds[1]),
            x1: f64::from(bounds[2]) + 1.0,
            y1: f64::from(bounds[3]) + 1.0,
        });
    }
    let rect = rect.or(raw.rect0);
    Some(Read { kind: "emf", raw, rect })
}

// ------------------------------------------------------------------------------------------------------------- WMF

fn wmf_record(d: &mut Drawer, objs: &mut Vec<Option<Obj>>, b: &[u8], p: usize, size: usize, fun: u16, ended: &mut bool) -> Option<()> {
    let q = p + 6;
    let i16v = |o: usize| i16_at(b, o).map(f64::from);
    let u16v = |o: usize| u16_at(b, o);
    let color_at = |o: usize| u32_at(b, o).map(rgb);
    let ansi = |o: usize, len: usize| decode("windows-1252", b.get(o..(o + len).min(b.len())).unwrap_or(&[]));
    let slot = |objs: &Vec<Option<Obj>>| objs.iter().position(Option::is_none).unwrap_or(objs.len());
    let store = |objs: &mut Vec<Option<Obj>>, o: Obj| {
        let i = slot(objs);
        if i == objs.len() {
            objs.push(Some(o));
        } else if let Some(s) = objs.get_mut(i) {
            *s = Some(o);
        }
    };
    let points_at = |o: usize, cnt: usize| -> Option<Vec<Pt>> {
        let mut out = Vec::new();
        for i in 0..cnt {
            out.push([i16v(o + 4 * i)?, i16v(o + 4 * i + 2)?]);
        }
        Some(out)
    };
    let dib = |o: usize, end: usize| -> Option<Bmp> {
        let s = b.get(o..end)?;
        if s.len() > 40 { dib_to_bmp(s) } else { None }
    };
    match fun {
        0 => *ended = true,
        0x0103 => d.dc.mode = u32::from(u16v(q)?),
        0x0102 => d.dc.bk = u32::from(u16v(q)?),
        0x0106 => d.dc.fill = u32::from(u16v(q)?),
        0x012e => d.dc.align = u32::from(u16v(q)?),
        0x0209 => d.dc.tc = color_at(q)?,
        0x0201 => d.dc.bc = color_at(q)?,
        0x020b => d.dc.wo = [i16v(q + 2)?, i16v(q)?],
        0x020c => {
            let (a, c) = (i16_at(b, q + 2)?, i16_at(b, q)?);
            d.dc.we = [nz1(i32::from(a)), nz1(i32::from(c))];
            d.dc.we_set = true;
        }
        0x020d => d.dc.vo = [i16v(q + 2)?, i16v(q)?],
        0x020e => {
            let (a, c) = (i16_at(b, q + 2)?, i16_at(b, q)?);
            d.dc.ve = [nz1(i32::from(a)), nz1(i32::from(c))];
            d.dc.ve_set = true;
        }
        0x001e => d.save(),
        0x0127 => d.restore(i64::from(i16_at(b, q)?)),
        0x0214 => d.dc.cp = [i16v(q + 2)?, i16v(q)?],
        0x0213 => {
            let to = [i16v(q + 2)?, i16v(q)?];
            let cp = d.dc.cp;
            d.shape(&[cp, to], false, false, true);
            d.dc.cp = to;
        }
        0x02fa => {
            let st = u16v(q)? & 15;
            store(objs, Obj::Pen(PenState { c: color_at(q + 6)?, w: i16v(q + 2)?.abs(), none: st == 5 }));
        }
        0x02fc => {
            let st = u16v(q)?;
            let def = if st == 1 {
                BrushDef::Null
            } else if st == 0 || st == 2 {
                BrushDef::Color(color_at(q + 2)?)
            } else {
                BrushDef::Pattern
            };
            store(objs, Obj::Brush(def));
        }
        0x02fb => {
            if size < 6 + 18 {
                return Some(());
            }
            let h = i16v(q)?;
            let esc = i16v(q + 4)?;
            let weight = i16v(q + 8)?;
            let n = (p + size).saturating_sub(q + 18).min(32);
            let face = ansi(q + 18, n);
            let face = face.split('\0').next().unwrap_or("").to_string();
            let f = Font::of(
                h,
                esc / 10.0 * std::f64::consts::PI / 180.0,
                weight >= 600.0,
                u8_at(b, q + 10).is_some_and(|v| v != 0),
                face,
                u8_at(b, q + 11).is_some_and(|v| v != 0),
                u8_at(b, q + 12).is_some_and(|v| v != 0),
            );
            store(objs, Obj::Font(f));
        }
        0x00f7 | 0x0142 | 0x01f9 => store(objs, Obj::Other),
        0x012d => {
            let o = objs.get(usize::from(u16v(q)?)).cloned().flatten();
            match o {
                Some(Obj::Pen(pn)) => d.dc.pen = pn,
                Some(Obj::Brush(BrushDef::Null)) => d.dc.brush = None,
                Some(Obj::Brush(BrushDef::Color(c))) => d.dc.brush = Some(c),
                Some(Obj::Brush(BrushDef::Pattern)) => {
                    d.skip("patterned brush");
                    d.dc.brush = None;
                }
                Some(Obj::Font(f)) => d.dc.font = f,
                _ => {}
            }
        }
        0x01f0 => {
            let i = usize::from(u16v(q)?);
            if let Some(s) = objs.get_mut(i) {
                *s = None;
            }
        }
        0x0325 | 0x0324 => {
            let cnt = usize::from(u16v(q)?);
            if q + 2 + cnt * 4 > p + size {
                return Some(());
            }
            let pts = points_at(q + 2, cnt)?;
            let gon = fun == 0x0324;
            d.shape(&pts, gon, gon, true);
        }
        0x0538 => {
            let np = usize::from(u16v(q)?);
            let mut counts = Vec::new();
            for i in 0..np {
                counts.push(usize::from(u16v(q + 2 + 2 * i)?));
            }
            let mut at = q + 2 + 2 * np;
            let mut rings = Vec::new();
            for c in counts {
                if at + c * 4 > p + size {
                    break;
                }
                rings.push(points_at(at, c)?);
                at += c * 4;
            }
            d.rings(&rings, true);
        }
        0x041b | 0x0418 => {
            let (bt, r, t, l) = (i16v(q)?, i16v(q + 2)?, i16v(q + 4)?, i16v(q + 6)?);
            if fun == 0x041b {
                d.shape(&[[l, t], [r, t], [r, bt], [l, bt]], true, true, true);
            } else {
                let mut v = Drawer::ellipse_full(l, t, r, bt).0;
                v.pop();
                d.shape(&v, true, true, true);
            }
        }
        0x061c => {
            let (bt, r, t, l) = (i16v(q + 4)?, i16v(q + 6)?, i16v(q + 8)?, i16v(q + 10)?);
            let v = Drawer::round_rect(l, t, r, bt, i16v(q + 2)?, i16v(q)?);
            d.shape(&v, true, true, true);
        }
        0x0817 | 0x081a | 0x0830 => {
            let (ey, ex, sy, sx, bt, r, t, l) =
                (i16v(q)?, i16v(q + 2)?, i16v(q + 4)?, i16v(q + 6)?, i16v(q + 8)?, i16v(q + 10)?, i16v(q + 12)?, i16v(q + 14)?);
            d.arc_shape(
                if fun == 0x0817 {
                    "arc"
                } else if fun == 0x081a {
                    "pie"
                } else {
                    "chord"
                },
                l,
                t,
                r,
                bt,
                sx,
                sy,
                ex,
                ey,
            );
        }
        0x0521 => {
            let len = usize::from(u16v(q)?);
            let at = q + 2;
            let pad = len + (len & 1);
            if at + pad + 4 > p + size {
                return Some(());
            }
            let s = ansi(at, len);
            d.text(&s, i16v(at + pad + 2)?, i16v(at + pad)?, &TextOpts { rect: None, clip_rect: None, adv: 0.0 });
        }
        0x0a32 => {
            let (y, x) = (i16v(q)?, i16v(q + 2)?);
            let len = usize::from(u16v(q + 4)?);
            let opt = u16v(q + 6)?;
            let mut at = q + 8;
            let mut rect = None;
            if opt & 6 != 0 {
                rect = Some([i16v(at)?, i16v(at + 2)?, i16v(at + 4)?, i16v(at + 6)?]);
                at += 8;
            }
            if at + len > p + size {
                return Some(());
            }
            let mut adv = 0.0;
            let dx_at = at + len + (len & 1);
            if dx_at + 2 * len <= p + size {
                for i in 0..len {
                    adv += i16v(dx_at + 2 * i)?;
                }
            }
            let s = ansi(at, len);
            d.text(
                &s,
                x,
                y,
                &TextOpts {
                    rect: if opt & 2 != 0 { rect } else { None },
                    clip_rect: if opt & 4 != 0 { rect } else { None },
                    adv: if adv > 0.0 { adv } else { 0.0 },
                },
            );
        }
        0x0f43 => {
            if size < 28 + 40 {
                return Some(());
            }
            d.image(dib(p + 28, p + size), i16v(p + 26)?, i16v(p + 24)?, i16v(p + 22)?, i16v(p + 20)?);
        }
        0x0b41 => {
            if size < 26 + 40 {
                return Some(());
            }
            d.image(dib(p + 26, p + size), i16v(p + 24)?, i16v(p + 22)?, i16v(p + 20)?, i16v(p + 18)?);
        }
        0x0940 => {
            if size <= 22 + 40 {
                let rop = u32_at(b, p + 6)?;
                let (h, w, y, x) = (i16v(p + 16)?, i16v(p + 18)?, i16v(p + 20)?, i16v(p + 22)?);
                let fill: Option<Option<String>> = match rop {
                    0x00f0_0021 => Some(d.dc.brush.clone()),
                    0x42 => Some(Some(rgb(0))),
                    0x00ff_0062 => Some(Some(rgb(0x00ff_ffff))),
                    _ => None,
                };
                let Some(fill) = fill else {
                    d.skip("DibBitBlt without a bitmap");
                    return Some(());
                };
                if fill.is_some() && w != 0.0 && h != 0.0 {
                    let keep = std::mem::replace(&mut d.dc.brush, fill);
                    d.shape(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], true, true, false);
                    d.dc.brush = keep;
                }
            } else {
                d.image(dib(p + 22, p + size), i16v(p + 20)?, i16v(p + 18)?, i16v(p + 16)?, i16v(p + 14)?);
            }
        }
        0x0d33 => {
            if size < 24 + 40 {
                return Some(());
            }
            d.image(dib(p + 24, p + size), i16v(p + 22)?, i16v(p + 20)?, i16v(p + 18)?, i16v(p + 16)?);
        }
        0x0104 | 0x0107 | 0x0035 | 0x0234 | 0x0626 | 0x0410 | 0x0412 | 0x0211 | 0x020f | 0x0105 | 0x0231 | 0x0108 | 0x020a | 0x0149 => {}
        0x0416 => d.clip_rect(i16v(q + 6)?, i16v(q + 4)?, i16v(q + 2)?, i16v(q)?),
        0x06ff => store(objs, Obj::Region),
        0x012c => {
            let o = objs.get(usize::from(u16v(q)?)).cloned().flatten();
            if matches!(o, Some(Obj::Region)) {
                d.skip("SelectClipRegion (clipping)");
            } else {
                d.clip_region(None, 5);
            }
        }
        0x0415 => d.skip(&format!("{} (clipping)", wmf_name(fun).unwrap_or("clip"))),
        _ => {
            let n = wmf_name(fun).map_or_else(|| format!("record 0x{fun:x}"), str::to_string);
            d.skip(&n);
        }
    }
    Some(())
}

/// [MS-WMF] -> items.
fn read_wmf(b: &[u8]) -> Option<Read> {
    let mut p = 0usize;
    let mut bbox: Option<[i16; 4]> = None;
    if u32_at(b, 0)? == 0x9ac6_cdd7 {
        if b.len() < 40 {
            return None;
        }
        bbox = Some([i16_at(b, 6)?, i16_at(b, 8)?, i16_at(b, 10)?, i16_at(b, 12)?]);
        p = 22;
    }
    if p + 18 > b.len() || ![1, 2].contains(&u16_at(b, p)?) || u16_at(b, p + 2)? != 9 {
        return None;
    }
    p += 18;
    let mut d = Drawer::new(3.7795, 3.7795);
    let mut objs: Vec<Option<Obj>> = Vec::new();
    let (mut ended, mut n) = (false, 0usize);
    while p + 6 <= b.len() && n < MAX_RECORDS {
        n += 1;
        let size = u32_at(b, p)? as usize * 2;
        let fun = u16_at(b, p + 4)?;
        if size < 6 || p + size > b.len() {
            return None;
        }
        if wmf_record(&mut d, &mut objs, b, p, size, fun, &mut ended).is_none() {
            d.skip(&format!("damaged record 0x{fun:x}"));
        }
        p += size;
        if ended {
            break;
        }
    }
    if !ended {
        return None;
    }
    let raw = d.result();
    let mut rect = raw.rect0;
    if rect.is_none() {
        if let Some(bb) = bbox {
            if bb[2] != bb[0] && bb[3] != bb[1] {
                let f = f64::from;
                rect = Some(Rect { x0: f(bb[0].min(bb[2])), y0: f(bb[1].min(bb[3])), x1: f(bb[0].max(bb[2])), y1: f(bb[1].max(bb[3])) });
            }
        }
    }
    Some(Read { kind: "wmf", raw, rect })
}

/// `readMetafile(bytes)`: a metafile (WMF, with or without the placeable header, or EMF) -> what it draws, or `None` when the
/// bytes are not a metafile or it draws nothing we can show.
pub fn read_metafile(b: &[u8]) -> Option<Mf> {
    if b.len() < 24 || b.len() > 64 * 1024 * 1024 {
        return None;
    }
    let mf = read_emf(b).or_else(|| read_wmf(b))?;
    if mf.raw.items.is_empty() {
        return None;
    }
    let rect = match mf.rect {
        Some(r) if r.x1 - r.x0 > 1e-9 && r.y1 - r.y0 > 1e-9 && [r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite()) => r,
        _ => {
            let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
            let mut grow = |x: f64, y: f64| {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            };
            for it in &mf.raw.items {
                match &it.kind {
                    ItemKind::Poly { pts, .. } => pts.iter().for_each(|q| grow(q[0], q[1])),
                    ItemKind::Img { x, y, w, h, .. } => {
                        grow(*x, *y);
                        grow(x + w, y + h);
                    }
                    ItemKind::Grad { x0, y0, x1, y1, .. } => {
                        grow(*x0, *y0);
                        grow(*x1, *y1);
                    }
                    ItemKind::Text { x, y, .. } => grow(*x, *y),
                }
            }
            if !(x1 - x0 > 1e-9 && y1 - y0 > 1e-9) {
                return None;
            }
            Rect { x0, y0, x1, y1 }
        }
    };
    Some(Mf { kind: mf.kind, rect, items: mf.raw.items, drawn: mf.raw.drawn, skipped: mf.raw.skipped, skipped_count: mf.raw.skipped_count })
}

// ------------------------------------------------------------------------------------------------ as entities

/// An entity's colour: an index (0) or "#rrggbb".
#[derive(Clone, Debug, PartialEq)]
pub enum MfColor {
    Index(i32),
    Hex(String),
}
/// Where a picture goes: its lower-left pixel and its two steps.
#[derive(Clone, Debug, PartialEq)]
pub struct MfPic {
    pub file: String,
    pub x: f64,
    pub y: f64,
    pub ux: f64,
    pub uy: f64,
    pub vx: f64,
    pub vy: f64,
    pub w: u32,
    pub h: u32,
}
/// What `metafileParts` makes (each is layer "0", `mf: true`).
#[derive(Clone, Debug, PartialEq)]
pub enum MfEntity {
    Hatch { color: String, loops: Vec<Vec<f64>> },
    Poly { color: MfColor, closed: bool, w: Option<f64>, pts: Vec<Pt>, pic: Option<MfPic> },
    Text { color: String, x: f64, y: f64, h: f64, rot: f64, s: String, ha: &'static str, wf: Option<f64> },
}
#[derive(Clone, Debug, PartialEq)]
pub struct MfPicture {
    pub key: String,
    pub name: String,
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub w: u32,
    pub h: u32,
}
#[derive(Clone, Debug)]
pub struct MfParts {
    pub entities: Vec<MfEntity>,
    pub pictures: Vec<MfPicture>,
    pub drawn: u32,
    pub skipped_count: u32,
    pub skipped: Vec<(String, u32)>,
}

fn bitmap_key(key: &str, i: usize, bmp: &Bmp) -> String {
    let mut h: u32 = 0x811c_9dc5;
    let step = (bmp.bytes.len() >> 12).max(1);
    let mut j = 0;
    while j < bmp.bytes.len() {
        h = (h ^ u32::from(bmp.bytes.get(j).copied().unwrap_or(0))).wrapping_mul(0x0100_0193);
        j += step;
    }
    format!("{key}-{i}-{h:x}.bmp")
}
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `metafileParts(mf, corners, key)`: the drawing as entities that fill a frame; `corners` = [upper left, upper right, lower
/// right, lower left] in the block's coordinates.
pub fn metafile_parts(mf: &Mf, corners: &[Pt; 4], key: &str) -> MfParts {
    let [ul, _ur, lr, ll] = *corners;
    let r = mf.rect;
    let (rw, rh) = (r.x1 - r.x0, r.y1 - r.y0);
    let ex = [lr[0] - ll[0], lr[1] - ll[1]];
    let ey = [ul[0] - ll[0], ul[1] - ll[1]];
    let sx = ex[0].hypot(ex[1]) / rw;
    let sy = ey[0].hypot(ey[1]) / rh;
    let w = |x: f64, y: f64| -> Pt {
        let u = (x - r.x0) / rw;
        let v = 1.0 - (y - r.y0) / rh;
        [ll[0] + u * ex[0] + v * ey[0], ll[1] + u * ex[1] + v * ey[1]]
    };
    let flat = |pts: &[Pt]| -> Vec<f64> { pts.iter().flat_map(|q| w(q[0], q[1])).collect() };
    let mut entities = Vec::new();
    let mut pictures = Vec::new();
    let mut i = 0usize;
    for it in &mf.items {
        match &it.kind {
            ItemKind::Poly { pts, rings, closed, pen, fill, .. } => {
                if let Some(f) = fill {
                    let mut loops = vec![flat(pts)];
                    loops.extend(rings.iter().map(|g| flat(g)));
                    entities.push(MfEntity::Hatch { color: f.clone(), loops });
                }
                if let Some(pen) = pen {
                    let wd = pen.w * (sx + sy) / 2.0;
                    let line = |pp: &[Pt], cl: bool| MfEntity::Poly {
                        color: MfColor::Hex(pen.c.clone()),
                        closed: cl,
                        w: (wd > 0.0 && pen.w > 1.2).then_some(wd),
                        pts: pp.iter().map(|q| w(q[0], q[1])).collect(),
                        pic: None,
                    };
                    entities.push(line(pts, *closed));
                    for g in rings {
                        entities.push(line(g, true));
                    }
                }
            }
            ItemKind::Text { x, y, ang, em, c, s, ha, .. } => {
                let a = w(*x, *y);
                let dd = w(x + ang.cos(), y - ang.sin());
                let rot = (dd[1] - a[1]).atan2(dd[0] - a[0]);
                entities.push(MfEntity::Text {
                    color: c.clone(),
                    x: a[0],
                    y: a[1],
                    h: em * 0.72 * sy,
                    rot: (rot + std::f64::consts::TAU) % std::f64::consts::TAU,
                    s: s.clone(),
                    ha,
                    wf: ((sx / sy - 1.0).abs() > 0.02).then_some(sx / sy),
                });
            }
            ItemKind::Img { x, y, w: iw, h: ih, flip_x, flip_y, bmp } => {
                let name = bitmap_key(key, i, bmp);
                i += 1;
                pictures.push(MfPicture {
                    key: name.clone(),
                    name: name.clone(),
                    bytes: bmp.bytes.clone(),
                    mime: bmp.mime,
                    w: bmp.w,
                    h: bmp.h,
                });
                let a = w(*x, y + ih);
                let b2 = w(x + iw, y + ih);
                let c = w(*x, *y);
                let (fx, fy) = (if *flip_x { -1.0 } else { 1.0 }, if *flip_y { -1.0 } else { 1.0 });
                let pic = MfPic {
                    file: name,
                    x: a[0] + if fx < 0.0 { b2[0] - a[0] } else { 0.0 } + if fy < 0.0 { c[0] - a[0] } else { 0.0 },
                    y: a[1] + if fx < 0.0 { b2[1] - a[1] } else { 0.0 } + if fy < 0.0 { c[1] - a[1] } else { 0.0 },
                    ux: fx * (b2[0] - a[0]) / f64::from(bmp.w),
                    uy: fx * (b2[1] - a[1]) / f64::from(bmp.w),
                    vx: fy * (c[0] - a[0]) / f64::from(bmp.h),
                    vy: fy * (c[1] - a[1]) / f64::from(bmp.h),
                    w: bmp.w,
                    h: bmp.h,
                };
                let ps = vec![a, b2, w(x + iw, *y), c];
                entities.push(MfEntity::Poly { color: MfColor::Index(0), closed: true, w: None, pts: ps, pic: Some(pic) });
            }
            ItemKind::Grad { x0, y0, x1, y1, c0, c1, .. } => {
                let hexv = |s: &str, o: usize| s.get(o..o + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).map_or(f64::NAN, f64::from);
                let mid: String = std::iter::once("#".to_string())
                    .chain([1usize, 3, 5].iter().map(|&o| hex2(js_round((hexv(c0, o) + hexv(c1, o)) / 2.0) as u32)))
                    .collect();
                entities.push(MfEntity::Hatch { color: mid, loops: vec![flat(&[[*x0, *y0], [*x1, *y0], [*x1, *y1], [*x0, *y1]])] });
            }
        }
    }
    MfParts { entities, pictures, drawn: mf.drawn, skipped_count: mf.skipped_count, skipped: mf.skipped.clone() }
}

/// `metafileFontFamily(name)`: a CSS font family for a metafile's font name: the font itself, a metric-compatible stand-in
/// where one is known, a generic one.
pub fn metafile_font_family(name: &str) -> String {
    let cleaned: String = name.chars().filter(|c| !"\"'\\;{}<>".contains(*c)).collect();
    let units: Vec<u16> = cleaned.trim().encode_utf16().take(64).collect();
    let n = String::from_utf16_lossy(&units);
    let l = n.to_lowercase();
    let mono =
        ["courier", "consolas", "lucida console", "monospace", "fixedsys", "terminal", "menlo", "monaco"].iter().any(|k| l.contains(k));
    let serif_kw = ["times", "georgia", "cambria", "garamond", "palatino", "book antiqua", "bookman", "century", "minion"]
        .iter()
        .any(|k| l.contains(k));
    // serif(?!.*sans): a "serif" with no "sans" after it on the same line
    let mut serif_re = false;
    let mut from = 0;
    while let Some(i) = l.get(from..).and_then(|t| t.find("serif")) {
        let after = l.get(from + i + 5..).unwrap_or("");
        let line = after.split(['\n', '\r', '\u{2028}', '\u{2029}']).next().unwrap_or("");
        if !line.contains("sans") {
            serif_re = true;
            break;
        }
        from += i + 1;
    }
    let generic = if mono {
        "monospace"
    } else if serif_kw || serif_re {
        "serif"
    } else {
        "sans-serif"
    };
    let twin = match l.as_str() {
        "calibri" => Some("Carlito"),
        "cambria" => Some("Caladea"),
        "arial" => Some("Liberation Sans"),
        "times new roman" => Some("Liberation Serif"),
        "courier new" => Some("Liberation Mono"),
        _ => None,
    };
    let mut out = String::new();
    if !n.is_empty() {
        out.push_str(&format!("\"{n}\", "));
    }
    if let Some(t) = twin {
        out.push_str(&format!("\"{t}\", "));
    }
    if generic == "sans-serif" {
        out.push_str("Arial, Helvetica, ");
    }
    out.push_str(generic);
    out
}
