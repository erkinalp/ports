//! pdf-vector.js (0.7 D7.24): the vector content of a PDF page, for PDFATTACH (snapping, plotting) and PDFIMPORT.
//!
//! The JavaScript's `extractPage(pdfjs, page, opts)` reads a page through pdf.js. This port takes what pdf.js would have given
//! it as plain data: [`PageInput`] (the page's `view` and `rotate`, its operator list as `fnArray` / `argsArray`, the text items
//! and styles of `getTextContent()`, and a lookup for the page objects it names) and [`Ops`] (pdf.js's `OPS` numbers). Everything
//! after that is ported: view matrix, sizes, colour and font helpers, subpaths, convexity and clipping, tiling-pattern line
//! families and cell marks, shading, shapes, text, pictures, and `segments_of`. Not ported: reading a PDF file into that data
//! (the PDF parser, content-stream interpreter and image decoders are pdf.js's; nothing in the tree does that yet), and a
//! browser `ImageBitmap` (a picture object that carries one is passed through as `bitmap: true`).
//! Names follow the JavaScript (`extractPage` -> [`extract_page`], `viewMatrix` -> [`view_matrix`], ...).
// Indices are into arrays whose length the code has just checked (a matrix of 6, a point of 2, a path's operands guarded by `ok`).
#![allow(clippy::indexing_slicing, clippy::type_complexity)]

use crate::jsmath::JsMath;
use cc_cad::js::{self, hypot, to_number};
use serde_json::Value;
use std::f64::consts::PI;

pub const MAX_SHAPES: usize = 300_000;
pub const MAX_TEXTS: usize = 60_000;
pub const MAX_PICS: usize = 200;
const MAX_PIC_PIXELS: f64 = 50e6;
pub const MAX_CLIP_PTS: usize = 512;
const MAX_CLIPS: usize = 64;
const MAX_CELL_OPS: usize = 4000;
const MAX_CELL_SEGS: usize = 200;
const MAX_PATTERN_SEGS: i64 = 40000;
const LATTICE: i64 = 12;
const MAX_CELL_MARKS: usize = 400;

pub type Pt = [f64; 2];
pub type Mat = [f64; 6];

/// pdf.js's `OPS` numbers that the reader looks at. A number the pdf.js build does not have is `i64::MIN` (never equal to an operator).
#[derive(Clone, Debug)]
pub struct Ops {
    pub save: i64,
    pub restore: i64,
    pub transform: i64,
    pub paint_form_x_object_begin: i64,
    pub paint_form_x_object_end: i64,
    pub clip: i64,
    pub eo_clip: i64,
    pub set_fill_color_n: i64,
    pub shading_fill: i64,
    pub set_dash: i64,
    pub set_line_width: i64,
    pub set_stroke_rgb_color: i64,
    pub set_fill_rgb_color: i64,
    pub begin_marked_content_props: i64,
    pub begin_marked_content: i64,
    pub end_marked_content: i64,
    pub paint_image_x_object: i64,
    pub paint_inline_image_x_object: i64,
    pub paint_image_mask_x_object: i64,
    pub paint_image_x_object_repeat: i64,
    pub paint_image_mask_x_object_repeat: i64,
    pub paint_jpeg_x_object: i64,
    pub construct_path: i64,
    pub end_path: i64,
    pub stroke: i64,
    pub close_stroke: i64,
    pub fill: i64,
    pub eo_fill: i64,
    pub fill_stroke: i64,
    pub eo_fill_stroke: i64,
    pub close_fill_stroke: i64,
    pub close_eo_fill_stroke: i64,
    /// the operators a line-only pattern cell may hold besides drawing (setLineWidth, setLineCap, setGState, colours, clip ...)
    pub quiet: Vec<i64>,
}
impl Ops {
    /// From pdf.js's `OPS` object (`{ save: 10, ... }`); a missing name is `i64::MIN`.
    pub fn from_value(o: &Value) -> Ops {
        let g = |k: &str| o.get(k).and_then(Value::as_i64).unwrap_or(i64::MIN);
        let quiet: Vec<i64> = [
            "setLineWidth",
            "setLineCap",
            "setLineJoin",
            "setMiterLimit",
            "setGState",
            "setStrokeRGBColor",
            "setFillRGBColor",
            "setStrokeTransparent",
            "setFillTransparent",
            "setFlatness",
            "setRenderingIntent",
            "dependency",
            "clip",
            "eoClip",
            "endPath",
            "beginMarkedContent",
            "beginMarkedContentProps",
            "endMarkedContent",
        ]
        .iter()
        .filter_map(|k| o.get(*k).and_then(Value::as_i64))
        .collect();
        Ops {
            save: g("save"),
            restore: g("restore"),
            transform: g("transform"),
            paint_form_x_object_begin: g("paintFormXObjectBegin"),
            paint_form_x_object_end: g("paintFormXObjectEnd"),
            clip: g("clip"),
            eo_clip: g("eoClip"),
            set_fill_color_n: g("setFillColorN"),
            shading_fill: g("shadingFill"),
            set_dash: g("setDash"),
            set_line_width: g("setLineWidth"),
            set_stroke_rgb_color: g("setStrokeRGBColor"),
            set_fill_rgb_color: g("setFillRGBColor"),
            begin_marked_content_props: g("beginMarkedContentProps"),
            begin_marked_content: g("beginMarkedContent"),
            end_marked_content: g("endMarkedContent"),
            paint_image_x_object: g("paintImageXObject"),
            paint_inline_image_x_object: g("paintInlineImageXObject"),
            paint_image_mask_x_object: g("paintImageMaskXObject"),
            paint_image_x_object_repeat: g("paintImageXObjectRepeat"),
            paint_image_mask_x_object_repeat: g("paintImageMaskXObjectRepeat"),
            paint_jpeg_x_object: g("paintJpegXObject"),
            construct_path: g("constructPath"),
            end_path: g("endPath"),
            stroke: g("stroke"),
            close_stroke: g("closeStroke"),
            fill: g("fill"),
            eo_fill: g("eoFill"),
            fill_stroke: g("fillStroke"),
            eo_fill_stroke: g("eoFillStroke"),
            close_fill_stroke: g("closeFillStroke"),
            close_eo_fill_stroke: g("closeEOFillStroke"),
            quiet,
        }
    }
}
/// An operator list: pdf.js's `fnArray` and `argsArray`.
#[derive(Clone, Debug, Default)]
pub struct OpList {
    pub fn_array: Vec<i64>,
    pub args: Vec<Value>,
}
impl OpList {
    /// From `{ fnArray, argsArray }`.
    pub fn from_value(v: &Value) -> Option<OpList> {
        let f = v.get("fnArray")?.as_array()?;
        let a = v.get("argsArray")?.as_array()?;
        Some(OpList { fn_array: f.iter().map(|x| x.as_i64().unwrap_or(i64::MIN)).collect(), args: a.clone() })
    }
}

fn mul(m: &Mat, k: &Mat) -> Mat {
    [
        m[0] * k[0] + m[2] * k[1],
        m[1] * k[0] + m[3] * k[1],
        m[0] * k[2] + m[2] * k[3],
        m[1] * k[2] + m[3] * k[3],
        m[0] * k[4] + m[2] * k[5] + m[4],
        m[1] * k[4] + m[3] * k[5] + m[5],
    ]
}
/// `Array.from(v)` of a value as six numbers (None when it is shorter than six or not an array).
fn mat_of(v: Option<&Value>) -> Option<Mat> {
    let a = v?.as_array()?;
    if a.len() < 6 {
        return None;
    }
    let n = |i: usize| to_number(&a[i]);
    Some([n(0), n(1), n(2), n(3), n(4), n(5)])
}
fn nums(v: &Value) -> Vec<f64> {
    v.as_array().map(|a| a.iter().map(to_number).collect()).unwrap_or_default()
}
fn at(v: Option<&Value>, i: usize) -> Option<&Value> {
    v?.as_array()?.get(i)
}
fn is_num_fin(v: Option<&Value>) -> bool {
    v.is_some_and(|x| to_number(x).is_finite())
}

/// PDF user space -> the page as displayed: lower-left origin, y up, the page's /Rotate (clockwise multiples of 90) applied.
pub fn view_matrix(view: [f64; 4], rotate: f64) -> Mat {
    let [x0, y0, x1, y1] = view;
    let (w, h) = (x1 - x0, y1 - y0);
    match ((rotate % 360.0) + 360.0) % 360.0 {
        90.0 => [0.0, -1.0, 1.0, 0.0, -y0, w + x0],
        180.0 => [-1.0, 0.0, 0.0, -1.0, w + x0, h + y0],
        270.0 => [0.0, 1.0, -1.0, 0.0, h + y0, -x0],
        _ => [1.0, 0.0, 0.0, 1.0, -x0, -y0],
    }
}
/// The displayed page's size [w, h] in points.
pub fn display_size(view: [f64; 4], rotate: f64) -> [f64; 2] {
    let (w, h) = ((view[2] - view[0]).abs(), (view[3] - view[1]).abs());
    if ((rotate % 180.0) + 180.0) % 180.0 == 90.0 { [h, w] } else { [w, h] }
}

fn hex2(v: f64) -> String {
    let r = js::max(0.0, js::min(255.0, js::round(v)));
    format!("{:02x}", if r.is_nan() { 0 } else { r as u32 })
}
fn is_hex6(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(u8::is_ascii_hexdigit)
}
/// A colour argument of pdf.js (a '#rrggbb' string, or an array of three 0-255 numbers) -> '#rrggbb', or None.
pub fn color_of(a: &Value) -> Option<String> {
    if let Value::String(s) = a {
        return if is_hex6(s) { Some(s.to_lowercase()) } else { None };
    }
    let c: &Value = match a {
        Value::Array(v) if v.len() == 1 => &v[0],
        other => other,
    };
    if let Value::String(_) = c {
        return color_of(c);
    }
    let arr = c.as_array()?;
    if arr.len() < 3 || !arr.iter().take(3).all(|x| to_number(x).is_finite()) {
        return None;
    }
    Some(format!("#{}{}{}", hex2(to_number(&arr[0])), hex2(to_number(&arr[1])), hex2(to_number(&arr[2]))))
}
/// The font family a text run names (pdf.js text styles), or "".
pub fn font_of(styles: &Value, name: &Value) -> String {
    if !js::truthy(Some(name)) {
        return String::new();
    }
    let key = js::to_js_string(name);
    match styles.get(&key).and_then(|s| s.get("fontFamily")) {
        Some(Value::String(f)) => js::slice16(f, 80),
        _ => String::new(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PathOp {
    M(f64, f64),
    L(f64, f64),
    C(f64, f64, f64, f64, f64, f64),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Sub {
    pub closed: bool,
    pub ops: Vec<PathOp>,
}
/// A pdf.js path (DrawOPS numbers and points) through `m` -> { closed, ops } per subpath.
pub fn subpaths(d: &[f64], m: &Mat) -> Vec<Sub> {
    let g = |i: usize| d.get(i).copied().unwrap_or(f64::NAN);
    let xf = |x: f64, y: f64| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
    let mut subs: Vec<Sub> = Vec::new();
    let (mut sx, mut sy, mut px, mut py) = (0.0, 0.0, 0.0, 0.0);
    let mut k = 0;
    while k < d.len() {
        let c = d[k];
        let have = !subs.is_empty();
        if c == 0.0 {
            let (x, y) = xf(g(k + 1), g(k + 2));
            if !(x.is_finite() && y.is_finite()) {
                break;
            }
            subs.push(Sub { closed: false, ops: vec![PathOp::M(x, y)] });
            sx = x;
            px = x;
            sy = y;
            py = y;
            k += 3;
        } else if c == 1.0 && have {
            let (x, y) = xf(g(k + 1), g(k + 2));
            if !(x.is_finite() && y.is_finite()) {
                break;
            }
            if let Some(s) = subs.last_mut() {
                s.ops.push(PathOp::L(x, y));
            }
            px = x;
            py = y;
            k += 3;
        } else if c == 2.0 && have {
            let (c1x, c1y) = xf(g(k + 1), g(k + 2));
            let (c2x, c2y) = xf(g(k + 3), g(k + 4));
            let (x, y) = xf(g(k + 5), g(k + 6));
            if ![c1x, c1y, c2x, c2y, x, y].iter().all(|v| v.is_finite()) {
                break;
            }
            if let Some(s) = subs.last_mut() {
                s.ops.push(PathOp::C(c1x, c1y, c2x, c2y, x, y));
            }
            px = x;
            py = y;
            k += 7;
        } else if c == 3.0 && have {
            let (qx, qy) = xf(g(k + 1), g(k + 2));
            let (x, y) = xf(g(k + 3), g(k + 4));
            if ![qx, qy, x, y].iter().all(|v| v.is_finite()) {
                break;
            }
            if let Some(s) = subs.last_mut() {
                s.ops.push(PathOp::C(
                    px + 2.0 / 3.0 * (qx - px),
                    py + 2.0 / 3.0 * (qy - py),
                    x + 2.0 / 3.0 * (qx - x),
                    y + 2.0 / 3.0 * (qy - y),
                    x,
                    y,
                ));
            }
            px = x;
            py = y;
            k += 5;
        } else if c == 4.0 && have {
            if let Some(s) = subs.last_mut() {
                s.closed = true;
            }
            px = sx;
            py = sy;
            k += 1;
        } else {
            break; // an operator this reader does not know: the rest of the path is dropped
        }
    }
    subs
}

// ---------------------------------------------------------------------------------------------------- clip outlines
pub fn area2(p: &[Pt]) -> f64 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let q = p[(i + 1) % p.len()];
        a += p[i][0] * q[1] - q[0] * p[i][1];
    }
    a
}
pub fn is_convex(p: &[Pt]) -> bool {
    let (mut sign, mut turn) = (0.0f64, 0.0f64);
    for i in 0..p.len() {
        let (a, b, c) = (p[i], p[(i + 1) % p.len()], p[(i + 2) % p.len()]);
        let (ux, uy, vx, vy) = (b[0] - a[0], b[1] - a[1], c[0] - b[0], c[1] - b[1]);
        let z = ux * vy - uy * vx;
        turn += z.jatan2(ux * vx + uy * vy);
        if z.abs() > 1e-9 {
            if sign != 0.0 && js::sign(z) != sign {
                return false;
            }
            sign = js::sign(z);
        }
    }
    turn.abs() < 2.0 * PI + 0.01
}
/// `subject` cut to the convex polygon `clip` (Sutherland-Hodgman).
pub fn cut_to(subject: &[Pt], clip: &[Pt]) -> Vec<Pt> {
    let mut out: Vec<Pt> = subject.to_vec();
    let s = js::sign(area2(clip));
    let dir = if s == 0.0 || s.is_nan() { 1.0 } else { s };
    let mut i = 0;
    while i < clip.len() && !out.is_empty() {
        let (a, b) = (clip[i], clip[(i + 1) % clip.len()]);
        let side = |p: Pt| dir * ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]));
        let mut next: Vec<Pt> = Vec::new();
        for k in 0..out.len() {
            let (p, q) = (out[k], out[(k + 1) % out.len()]);
            let (sp, sq) = (side(p), side(q));
            if sp >= -1e-9 {
                next.push(p);
            }
            if (sp > 1e-9 && sq < -1e-9) || (sp < -1e-9 && sq > 1e-9) {
                let u = sp / (sp - sq);
                next.push([p[0] + u * (q[0] - p[0]), p[1] + u * (q[1] - p[1])]);
            }
        }
        out = next
            .iter()
            .enumerate()
            .filter(|(k, p)| *k == 0 || hypot(p[0] - next[k - 1][0], p[1] - next[k - 1][1]) > 1e-7)
            .map(|(_, p)| *p)
            .collect();
        if out.len() > 1 && hypot(out[0][0] - out[out.len() - 1][0], out[0][1] - out[out.len() - 1][1]) <= 1e-7 {
            out.pop();
        }
        if out.len() > MAX_CLIP_PTS * 2 {
            break;
        }
        i += 1;
    }
    out
}
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub pts: Vec<Pt>,
    pub convex: bool,
    pub approx: bool,
}
fn bez(p0: Pt, o: &[f64; 6], t: f64) -> Pt {
    let u = 1.0 - t;
    [
        u * u * u * p0[0] + 3.0 * u * u * t * o[0] + 3.0 * u * t * t * o[2] + t * t * t * o[4],
        u * u * u * p0[1] + 3.0 * u * u * t * o[1] + 3.0 * u * t * t * o[3] + t * t * t * o[5],
    ]
}
/// A clip path's subpaths -> one outline (the largest; curves as short pieces; at most MAX_CLIP_PTS corners).
pub fn clip_outline(subs: &[Sub]) -> Outline {
    let mut best: Option<Vec<Pt>> = None;
    let (mut many, mut approx) = (0, false);
    for s in subs {
        let mut pts: Vec<Pt> = Vec::new();
        let (mut px, mut py) = (0.0, 0.0);
        for o in &s.ops {
            if pts.len() > MAX_CLIP_PTS * 8 {
                approx = true;
                break;
            }
            match o {
                PathOp::C(a, b, c, d, e, f) => {
                    for k in 1..=12 {
                        pts.push(bez([px, py], &[*a, *b, *c, *d, *e, *f], f64::from(k) / 12.0));
                    }
                    px = *e;
                    py = *f;
                }
                PathOp::M(x, y) | PathOp::L(x, y) => {
                    px = *x;
                    py = *y;
                    pts.push([px, py]);
                }
            }
        }
        while pts.len() > 1 && hypot(pts[0][0] - pts[pts.len() - 1][0], pts[0][1] - pts[pts.len() - 1][1]) <= 1e-7 {
            pts.pop();
        }
        if pts.len() < 3 {
            continue;
        }
        many += 1;
        if best.as_ref().is_none_or(|b| area2(&pts).abs() > area2(b).abs()) {
            best = Some(pts);
        }
    }
    let Some(mut best) = best else { return Outline { pts: vec![], convex: true, approx } };
    if many > 1 {
        approx = true;
    }
    if best.len() > MAX_CLIP_PTS {
        let step = best.len().div_ceil(MAX_CLIP_PTS);
        best = best.iter().enumerate().filter(|(i, _)| i % step == 0).map(|(_, p)| *p).collect();
        approx = true;
    }
    let convex = is_convex(&best);
    Outline { pts: best, convex, approx }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Clipped {
    /// all of the picture shows
    All,
    Hidden,
    Part {
        pts: Vec<Pt>,
        approx: bool,
    },
}
/// The part of a picture (matrix `m` of its unit square) that the clips let through.
pub fn clip_picture(m: &Mat, clips: &[Outline]) -> Clipped {
    let quad: Vec<Pt> = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
        .iter()
        .map(|p| [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]])
        .collect();
    let whole = area2(&quad).abs();
    let mut shown = quad;
    let mut approx = false;
    for c in clips {
        if c.pts.len() < 3 {
            return Clipped::Hidden;
        }
        let before = area2(&shown).abs();
        let next = if c.convex {
            cut_to(&shown, &c.pts)
        } else if is_convex(&shown) {
            cut_to(&c.pts, &shown)
        } else {
            approx = true;
            continue;
        };
        if next.len() < 3 || area2(&next).abs() <= whole * 1e-9 {
            return Clipped::Hidden;
        }
        if c.approx && area2(&next).abs() < before * (1.0 - 1e-6) {
            approx = true;
        }
        shown = next;
    }
    if area2(&shown).abs() >= whole * (1.0 - 1e-4) {
        return Clipped::All;
    }
    if shown.len() > MAX_CLIP_PTS {
        let step = shown.len().div_ceil(MAX_CLIP_PTS);
        shown = shown.iter().enumerate().filter(|(i, _)| i % step == 0).map(|(_, p)| *p).collect();
        approx = true;
    }
    Clipped::Part { pts: shown, approx }
}

// ---------------------------------------------------------------------------------------------------- tiling patterns
pub type Seg = [f64; 4];
fn quiet(o: &Ops, f: i64) -> bool {
    o.quiet.contains(&f)
}
/// The straight stroked pieces of a pattern cell, in pattern space, cut to the cell's box; None when the cell holds anything else.
pub fn cell_segments(o: &Ops, ir: &OpList, bx: [f64; 4]) -> Option<(Vec<Seg>, Option<String>)> {
    if ir.fn_array.len() > MAX_CELL_OPS {
        return None;
    }
    let mut ctm: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut color: Option<String> = None;
    let mut stack: Vec<Mat> = Vec::new();
    let mut segs: Vec<Seg> = Vec::new();
    let [bx0, by0, bx1, by1] = bx;
    fn add(segs: &mut Vec<Seg>, bx: [f64; 4], ax: f64, ay: f64, cx: f64, cy: f64) {
        let (dx, dy) = (cx - ax, cy - ay);
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        for (p, q) in [(-dx, ax - bx[0]), (dx, bx[2] - ax), (-dy, ay - bx[1]), (dy, bx[3] - ay)] {
            if p == 0.0 {
                if q < -1e-6 {
                    return;
                }
                continue;
            }
            let r = q / p;
            if p < 0.0 {
                t0 = js::max(t0, r);
            } else {
                t1 = js::min(t1, r);
            }
        }
        if t1 - t0 > 1e-9 && hypot(dx, dy) * (t1 - t0) > 1e-6 {
            segs.push([ax + t0 * dx, ay + t0 * dy, ax + t1 * dx, ay + t1 * dy]);
        }
    }
    let boxv = [bx0, by0, bx1, by1];
    for (i, &f) in ir.fn_array.iter().enumerate() {
        let a = ir.args.get(i);
        if f == o.save {
            stack.push(ctm);
        } else if f == o.restore {
            ctm = stack.pop().unwrap_or(ctm);
        } else if f == o.transform && a.and_then(Value::as_array).is_some_and(|x| x.len() >= 6) {
            if let Some(k) = mat_of(a) {
                ctm = mul(&ctm, &k);
            }
        } else if f == o.paint_form_x_object_begin {
            stack.push(ctm);
            if let Some(k) = mat_of(at(a, 0)) {
                ctm = mul(&ctm, &k);
            }
        } else if f == o.paint_form_x_object_end {
            ctm = stack.pop().unwrap_or(ctm);
        } else if f == o.set_dash {
            if at(a, 0).is_some_and(|d| d.as_array().is_some_and(|x| !x.is_empty()) || d.as_str().is_some_and(|s| !s.is_empty())) {
                return None;
            }
        } else if f == o.set_stroke_rgb_color {
            if let Some(c) = a.and_then(color_of) {
                color = Some(c);
            }
        } else if f == o.construct_path {
            let op = at(a, 0).and_then(Value::as_i64);
            let d = at(at(a, 1), 0);
            if op == Some(o.end_path) {
                continue;
            }
            if !(op == Some(o.stroke) || op == Some(o.close_stroke)) {
                return None; // a filled mark is not a line
            }
            let Some(d) = d.filter(|d| js::truthy(Some(d))) else { continue };
            for sub in subpaths(&nums(d), &ctm) {
                let (mut px, mut py, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0);
                for op_ in &sub.ops {
                    match op_ {
                        PathOp::M(x, y) => {
                            px = *x;
                            sx = *x;
                            py = *y;
                            sy = *y;
                        }
                        PathOp::C(..) => return None,
                        PathOp::L(x, y) => {
                            add(&mut segs, boxv, px, py, *x, *y);
                            px = *x;
                            py = *y;
                            if segs.len() > MAX_CELL_SEGS {
                                return None;
                            }
                        }
                    }
                }
                if sub.closed || op == Some(o.close_stroke) {
                    add(&mut segs, boxv, px, py, sx, sy);
                }
            }
        } else if !quiet(o, f) {
            return None; // text, a picture, a shade, another pattern
        }
    }
    if segs.is_empty() { None } else { Some((segs, color)) }
}

/// The greatest length both are whole multiples of (within eps).
pub fn common_step(a: f64, b: f64, eps: f64) -> f64 {
    let (mut x, mut y) = (a.abs(), b.abs());
    if x < y {
        std::mem::swap(&mut x, &mut y);
    }
    let mut i = 0;
    while i < 40 && y > eps {
        let r = x % y;
        x = y;
        y = if r > y - eps { 0.0 } else { r };
        i += 1;
    }
    x
}
#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    pub ux: f64,
    pub uy: f64,
    pub gap: f64,
    pub c: f64,
}
/// Cell pieces repeated every (xs, ys) -> the sets of unbroken parallel lines they make, or None.
pub fn line_families(segs: &[Seg], xs: f64, ys: f64) -> Option<Vec<Family>> {
    struct G {
        a: f64,
        list: Vec<Seg>,
    }
    let mut groups: Vec<G> = Vec::new();
    for s in segs {
        let mut a = (s[3] - s[1]).jatan2(s[2] - s[0]);
        a = ((a % PI) + PI) % PI;
        let found = groups.iter().position(|q| js::min((q.a - a).abs(), PI - (q.a - a).abs()) < 0.01);
        let gi = match found {
            Some(i) => i,
            None => {
                if groups.len() >= 2 {
                    return None;
                }
                groups.push(G { a, list: vec![] });
                groups.len() - 1
            }
        };
        groups[gi].list.push(*s);
    }
    let big = js::max(xs, ys);
    let mut out = Vec::new();
    for g in &groups {
        let (ux, uy) = (g.a.jcos(), g.a.jsin());
        let (nx, ny) = (-uy, ux);
        let mut p = f64::INFINITY;
        for i in -LATTICE..=LATTICE {
            for j in -LATTICE..=LATTICE {
                let (vx, vy) = (i as f64 * xs, j as f64 * ys);
                let len = hypot(vx, vy);
                if len > 0.0 && len < p && (vx * nx + vy * ny).abs() <= 2e-3 * big {
                    p = len;
                }
            }
        }
        if !p.is_finite() {
            return None;
        }
        let (a, b) = ((nx * xs).abs(), (ny * ys).abs());
        let step = if a <= 2e-3 * big {
            b
        } else if b <= 2e-3 * big {
            a
        } else {
            common_step(a, b, 4e-3 * big)
        };
        if !(step > big / 200.0) {
            return None;
        }
        let tol = 0.02 * step;
        let modf = |v: f64| ((v % step) + step) % step;
        let apart = |p: f64, q: f64| {
            let d = modf(p - q);
            js::min(d, step - d)
        };
        struct Row {
            o: f64,
            list: Vec<Seg>,
        }
        let mut rows: Vec<Row> = Vec::new();
        for s in &g.list {
            let o = (s[0] + s[2]) / 2.0 * nx + (s[1] + s[3]) / 2.0 * ny;
            let ri = match rows.iter().position(|q| apart(q.o, o) <= tol) {
                Some(i) => i,
                None => {
                    if rows.len() >= 16 {
                        return None;
                    }
                    rows.push(Row { o: modf(o), list: vec![] });
                    rows.len() - 1
                }
            };
            rows[ri].list.push(*s);
        }
        for r in &rows {
            let mut spans: Vec<[f64; 2]> = Vec::new();
            for s in &r.list {
                let o = (s[0] + s[2]) / 2.0 * nx + (s[1] + s[3]) / 2.0 * ny;
                let (t0, t1) = (s[0] * ux + s[1] * uy, s[2] * ux + s[3] * uy);
                for i in -LATTICE..=LATTICE {
                    for j in -LATTICE..=LATTICE {
                        if (o + i as f64 * xs * nx + j as f64 * ys * ny - r.o).abs() > tol {
                            continue;
                        }
                        let dt = i as f64 * xs * ux + j as f64 * ys * uy;
                        let (lo, hi) = (js::min(t0, t1) + dt, js::max(t0, t1) + dt);
                        if hi > -tol && lo < p + tol {
                            spans.push([lo, hi]);
                        }
                    }
                }
            }
            spans.sort_by(|p, q| p[0].partial_cmp(&q[0]).unwrap_or(std::cmp::Ordering::Equal));
            let mut reach = 0.0;
            for [lo, hi] in &spans {
                if *lo > reach + tol {
                    break;
                }
                reach = js::max(reach, *hi);
            }
            if reach < p - tol {
                return None;
            }
        }
        let mut os: Vec<f64> = rows.iter().map(|r| r.o).collect();
        os.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
        let gap = step / os.len() as f64;
        if os.iter().enumerate().any(|(i, v)| i > 0 && (v - os[i - 1] - gap).abs() > 0.04 * gap) {
            return None;
        }
        out.push(Family { ux, uy, gap, c: os[0] });
    }
    if out.is_empty() { None } else { Some(out) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CellMarks {
    /// "dots" | "lines" | "curves" | "picture"
    pub marks: &'static str,
    pub bx: [f64; 4],
    pub at: Option<Vec<Pt>>,
    pub segs: Option<Vec<Seg>>,
    pub color: Option<String>,
}
struct Mark {
    pts: Vec<Pt>,
    closed: bool,
    curved: bool,
    dot: bool,
    c: Pt,
}
/// What a tiling cell that is not a set of straight lines holds: its marks as short segments (curves flattened), and their kind.
pub fn cell_marks(o: &Ops, ir: &OpList, bx: [f64; 4]) -> Option<CellMarks> {
    if ir.fn_array.len() > MAX_CELL_OPS {
        return None;
    }
    let mut ctm: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let (mut color, mut fill_color): (Option<String>, Option<String>) = (None, None);
    let mut lw = 1.0;
    let mut stack: Vec<Mat> = Vec::new();
    let mut marks: Vec<Mark> = Vec::new();
    let mut picture = false;
    let [bx0, by0, bx1, by1] = bx;
    let size = {
        let s = js::max(bx1 - bx0, by1 - by0);
        if s == 0.0 || s.is_nan() { 1.0 } else { s }
    };
    let imgs = [o.paint_image_x_object, o.paint_inline_image_x_object, o.paint_image_mask_x_object, o.paint_jpeg_x_object];
    let mut i = 0;
    while i < ir.fn_array.len() && marks.len() < MAX_CELL_MARKS {
        let f = ir.fn_array[i];
        let a = ir.args.get(i);
        i += 1;
        if f == o.save {
            stack.push(ctm);
        } else if f == o.restore {
            ctm = stack.pop().unwrap_or(ctm);
        } else if f == o.transform && a.and_then(Value::as_array).is_some_and(|x| x.len() >= 6) {
            if let Some(k) = mat_of(a) {
                ctm = mul(&ctm, &k);
            }
        } else if f == o.set_stroke_rgb_color {
            if let Some(c) = a.and_then(color_of) {
                color = Some(c);
            }
        } else if f == o.set_fill_rgb_color {
            if let Some(c) = a.and_then(color_of) {
                fill_color = Some(c);
            }
        } else if f == o.set_line_width {
            if let Some(v) = at(a, 0).map(to_number).filter(|v| v.is_finite()) {
                lw = v;
            }
        } else if imgs.contains(&f) {
            if (ctm[0] * ctm[3] - ctm[1] * ctm[2]).abs().sqrt() <= size * 0.6 {
                marks.push(Mark {
                    pts: vec![],
                    closed: false,
                    curved: false,
                    dot: true,
                    c: [(ctm[0] + ctm[2]) / 2.0 + ctm[4], (ctm[1] + ctm[3]) / 2.0 + ctm[5]],
                });
            } else {
                picture = true;
            }
        } else if f == o.construct_path {
            let op = at(a, 0).and_then(Value::as_i64);
            let d = at(at(a, 1), 0);
            let Some(d) = d.filter(|d| js::truthy(Some(d))) else { continue };
            if op == Some(o.end_path) {
                continue;
            }
            let filled = op != Some(o.stroke) && op != Some(o.close_stroke);
            for sub in subpaths(&nums(d), &ctm) {
                if marks.len() >= MAX_CELL_MARKS {
                    break;
                }
                let mut pts: Vec<Pt> = Vec::new();
                let (mut px, mut py, mut curved) = (0.0, 0.0, false);
                for op_ in &sub.ops {
                    match op_ {
                        PathOp::C(a1, b1, c1, d1, e1, f1) => {
                            curved = true;
                            for k in 1..=6 {
                                pts.push(bez([px, py], &[*a1, *b1, *c1, *d1, *e1, *f1], f64::from(k) / 6.0));
                            }
                            px = *e1;
                            py = *f1;
                        }
                        PathOp::M(x, y) | PathOp::L(x, y) => {
                            px = *x;
                            py = *y;
                            pts.push([px, py]);
                        }
                    }
                }
                let closed = sub.closed || op == Some(o.close_stroke) || (filled && pts.len() > 2);
                let xs: Vec<f64> = pts.iter().map(|p| p[0]).collect();
                let ys: Vec<f64> = pts.iter().map(|p| p[1]).collect();
                let (xmax, xmin) = (xs.iter().copied().fold(f64::NEG_INFINITY, js::max), xs.iter().copied().fold(f64::INFINITY, js::min));
                let (ymax, ymin) = (ys.iter().copied().fold(f64::NEG_INFINITY, js::max), ys.iter().copied().fold(f64::INFINITY, js::min));
                let (w, h) = if pts.is_empty() { (0.0, 0.0) } else { (xmax - xmin, ymax - ymin) };
                let dot = !pts.is_empty() && js::max(w, h) <= size * 0.45 && (filled || closed || js::max(w, h) <= lw * 1.5 + 1e-9);
                if !pts.is_empty() {
                    marks.push(Mark { pts, closed, curved, dot, c: [(xmax + xmin) / 2.0, (ymax + ymin) / 2.0] });
                }
            }
        }
    }
    if marks.is_empty() {
        return if picture { Some(CellMarks { marks: "picture", bx, at: None, segs: None, color: None }) } else { None };
    }
    let dots = marks.iter().all(|m| m.dot);
    let mut segs: Vec<Seg> = Vec::new();
    if !dots {
        for m in &marks {
            for k in 1..m.pts.len() {
                segs.push([m.pts[k - 1][0], m.pts[k - 1][1], m.pts[k][0], m.pts[k][1]]);
            }
            if m.closed && m.pts.len() > 2 {
                let l = m.pts[m.pts.len() - 1];
                segs.push([l[0], l[1], m.pts[0][0], m.pts[0][1]]);
            }
            if segs.len() > MAX_CELL_SEGS {
                break;
            }
        }
    }
    let kind = if dots {
        "dots"
    } else if marks.iter().any(|m| m.curved) {
        "curves"
    } else {
        "lines"
    };
    segs.truncate(MAX_CELL_SEGS);
    Some(CellMarks {
        marks: kind,
        bx,
        at: if dots { Some(marks.iter().take(16).map(|m| m.c).collect()) } else { None },
        segs: if dots { None } else { Some(segs) },
        color: fill_color.or(color),
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shading {
    /// "axial" | "radial"
    pub kind: &'static str,
    pub p0: Pt,
    pub p1: Pt,
    pub r0: f64,
    pub r1: f64,
    pub stops: Vec<(f64, String)>,
}
/// pdf.js's shading IR ['RadialAxial', kind, bbox, stops, p0, p1, r0, r1] through `m` (shading space -> page).
pub fn shading_of(ir: &Value, m: &Mat) -> Option<Shading> {
    let arr = ir.as_array()?;
    if arr.first().and_then(Value::as_str) != Some("RadialAxial") {
        return None;
    }
    let kind = arr.get(1).and_then(Value::as_str);
    let raw: &[Value] = arr.get(3).and_then(Value::as_array).map_or(&[], Vec::as_slice);
    let stops: Vec<(f64, String)> = raw
        .iter()
        .take(512)
        .filter(|x| is_num_fin(at(Some(x), 0)) && at(Some(x), 1).is_some_and(|c| c.as_str().is_some_and(is_hex6)))
        .map(|x| (js::max(0.0, js::min(1.0, to_number(&x[0]))), x[1].as_str().unwrap_or_default().to_lowercase()))
        .collect();
    let (a, b) = (arr.get(4), arr.get(5));
    let truthy = |v: Option<&Value>| js::truthy(v);
    if stops.len() < 2 || !truthy(a) || !truthy(b) {
        return None;
    }
    let p = |v: Option<&Value>| -> Pt {
        let g = |i: usize| at(v, i).map_or(f64::NAN, to_number);
        [m[0] * g(0) + m[2] * g(1) + m[4], m[1] * g(0) + m[3] * g(1) + m[5]]
    };
    let (p0, p1) = (p(a), p(b));
    let k = (m[0] * m[3] - m[1] * m[2]).abs().sqrt();
    if ![p0[0], p0[1], p1[0], p1[1], k].iter().all(|v| v.is_finite()) {
        return None;
    }
    let r = |v: Option<&Value>| {
        let n = v.map_or(f64::NAN, to_number);
        if n.is_nan() || n == 0.0 { 0.0 } else { n }
    };
    Some(Shading {
        kind: if kind == Some("radial") { "radial" } else { "axial" },
        p0,
        p1,
        r0: r(arr.get(6)) * k,
        r1: r(arr.get(7)) * k,
        stops,
    })
}
/// The part of the page the clips let through, as one outline (page points).
pub fn clip_region(clips: &[Outline], w: f64, h: f64) -> Vec<Pt> {
    let mut region: Vec<Pt> = vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    for c in clips {
        if c.pts.len() < 3 {
            return vec![];
        }
        region = if c.convex {
            cut_to(&region, &c.pts)
        } else if is_convex(&region) {
            cut_to(&c.pts, &region)
        } else {
            c.pts.clone()
        };
        if region.len() < 3 {
            return vec![];
        }
    }
    region
}

#[derive(Clone, Debug, PartialEq)]
pub struct PatFamily {
    pub dx: f64,
    pub dy: f64,
    pub gap: f64,
    pub ox: f64,
    pub oy: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct CellOut {
    pub marks: CellMarks,
    pub m: Mat,
    pub xs: f64,
    pub ys: f64,
}
/// A shape's fill pattern: families (straight lines that tile), or a cell, or a shading, or nothing readable (`step` only).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Pattern {
    pub families: Option<Vec<PatFamily>>,
    pub step: Option<f64>,
    pub cell: Option<CellOut>,
    pub shading: Option<Shading>,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PatternRead {
    pub pattern: Pattern,
    pub color: Option<String>,
}
pub struct Budget {
    pub segs: i64,
    pub marks: i64,
}
impl Default for Budget {
    fn default() -> Self {
        Budget { segs: MAX_PATTERN_SEGS, marks: MAX_PATTERN_SEGS }
    }
}
/// pdf.js's pattern argument of setFillColorN, with `base` = the matrix of the content that names it.
pub fn read_pattern(o: &Ops, a: Option<&Value>, base: &Mat, budget: &mut Budget) -> PatternRead {
    if at(a, 0).and_then(Value::as_str) != Some("TilingPattern") {
        return PatternRead { pattern: Pattern { families: None, step: Some(0.0), ..Default::default() }, color: None };
    }
    let g = |i: usize| at(a, i);
    let (color, ir_v, matrix, bbox, xstep, ystep, paint_type) = (g(1), g(2), g(3), g(4), g(5), g(6), g(7));
    let m = match mat_of(matrix) {
        Some(k) => mul(base, &k),
        None => *base,
    };
    let (xs, ys) = (xstep.map_or(f64::NAN, to_number).abs(), ystep.map_or(f64::NAN, to_number).abs());
    let det = m[0] * m[3] - m[1] * m[2];
    let step = {
        let s = js::max(xs, ys) * det.abs().sqrt();
        if s.is_nan() { 0.0 } else { s }
    };
    let none = PatternRead { pattern: Pattern { families: None, step: Some(step), ..Default::default() }, color: None };
    let bb = bbox.and_then(Value::as_array).filter(|b| b.len() >= 4);
    if !(xs > 0.0) || !(ys > 0.0) || !(det.abs() > 0.0) || bb.is_none() {
        return none;
    }
    let bb: Vec<f64> = bb.map(|b| b.iter().map(to_number).collect()).unwrap_or_default();
    let bx = [js::min(bb[0], bb[2]), js::min(bb[1], bb[3]), js::max(bb[0], bb[2]), js::max(bb[1], bb[3])];
    let ir = ir_v.and_then(OpList::from_value);
    let cell = if budget.segs > 0 { ir.as_ref().and_then(|ir| cell_segments(o, ir, bx)) } else { None };
    if let Some((segs, _)) = &cell {
        budget.segs -= segs.len() as i64;
    }
    let fam = cell.as_ref().and_then(|(segs, _)| line_families(segs, xs, ys));
    let paint2 = paint_type.map(to_number) == Some(2.0);
    let Some(fam) = fam else {
        let marks = if budget.marks > 0 { ir.as_ref().and_then(|ir| cell_marks(o, ir, bx)) } else { None };
        let Some(marks) = marks else { return none };
        let used = marks.segs.as_ref().map(Vec::len).filter(|n| *n > 0).or(marks.at.as_ref().map(Vec::len).filter(|n| *n > 0)).unwrap_or(1);
        budget.marks -= used as i64;
        let own = marks.color.clone();
        let mut cm = marks;
        cm.color = None;
        return PatternRead {
            pattern: Pattern { families: None, step: Some(step), cell: Some(CellOut { marks: cm, m, xs, ys }), shading: None },
            color: if paint2 { color.and_then(color_of) } else { own },
        };
    };
    let families = fam
        .iter()
        .map(|f| {
            let (vx, vy) = (m[0] * f.ux + m[2] * f.uy, m[1] * f.ux + m[3] * f.uy);
            let len = hypot(vx, vy);
            let (x, y) = (-f.uy * f.c, f.ux * f.c);
            PatFamily {
                dx: vx / len,
                dy: vy / len,
                gap: f.gap * det.abs() / len,
                ox: m[0] * x + m[2] * y + m[4],
                oy: m[1] * x + m[3] * y + m[5],
            }
        })
        .collect();
    let cell_color = cell.and_then(|c| c.1);
    PatternRead {
        pattern: Pattern { families: Some(families), ..Default::default() },
        color: if paint2 { color.and_then(color_of) } else { cell_color },
    }
}

// ---------------------------------------------------------------------------------------------------- the page
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub stroke: Option<String>,
    pub fill: Option<String>,
    pub eo: bool,
    pub lw: f64,
    pub pattern: Option<Pattern>,
    pub dash: Option<Vec<f64>>,
    /// Some("sh") for a shape made by the `sh` operator
    pub shade: Option<&'static str>,
    pub subs: Vec<Sub>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub s: String,
    pub font: Option<String>,
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub rot: f64,
    pub w: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub m: Mat,
    pub w: f64,
    pub h: f64,
    pub rgb: Vec<u8>,
    pub alpha: Option<Vec<u8>>,
    /// the browser's decoded bitmap (not carried here)
    pub bitmap: bool,
    pub clip: Option<Vec<Pt>>,
    pub clip_approx: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct PageVec {
    pub w: f64,
    pub h: f64,
    pub shapes: Vec<Shape>,
    pub texts: Vec<Text>,
    pub images: usize,
    pub pictures: Vec<Picture>,
    pub pic_skipped: usize,
    pub truncated: bool,
}
/// What pdf.js gives for a page, as data.
pub struct PageInput<'a> {
    pub view: [f64; 4],
    pub rotate: f64,
    pub ops: &'a OpList,
    /// `getTextContent().items` (each `{ str, transform, width, fontName }`) and `.styles`
    pub text_items: &'a [Value],
    pub text_styles: &'a Value,
    /// a page object by id (shadings, pictures); None when pdf.js has none (the JavaScript waits at most two seconds)
    pub object: &'a dyn Fn(&str) -> Option<Value>,
    /// a layer's visibility from a marked-content properties object (`isVisible`); None = no layers
    pub is_visible: Option<&'a dyn Fn(&Value) -> Option<bool>>,
}
#[derive(Clone)]
struct State {
    ctm: Mat,
    lw: f64,
    sc: String,
    fc: String,
    dash: Option<Vec<f64>>,
    clips: Vec<Outline>,
    pat: Option<PatternRead>,
    base: Mat,
}
/// The page's vector shapes, text and pictures, in displayed-page points. (`maxShapes` and `maxTexts` are the JavaScript's options.)
pub fn extract_page(o: &Ops, page: &PageInput, max_shapes: usize, max_texts: usize) -> PageVec {
    let [w, h] = display_size(page.view, page.rotate);
    let v = view_matrix(page.view, page.rotate);
    let (fnv, args) = (&page.ops.fn_array, &page.ops.args);
    let mut shapes: Vec<Shape> = Vec::new();
    let mut st = State { ctm: v, lw: 1.0, sc: "#000000".into(), fc: "#000000".into(), dash: None, clips: vec![], pat: None, base: v };
    let (mut images, mut truncated) = (0usize, false);
    struct Pic {
        m: Mat,
        r: Option<Value>,
        repeat: bool,
        clips: Vec<Outline>,
    }
    let mut pics: Vec<Pic> = Vec::new();
    let mut masks = 0usize;
    let mut pending_clip = false;
    let mut budget = Budget::default();
    let mut stack: Vec<State> = Vec::new();
    let mut mc: Vec<bool> = Vec::new();
    let mut off = 0i64;
    let scale_of = |m: &Mat| {
        let s = (m[0] * m[3] - m[1] * m[2]).abs().sqrt();
        if s == 0.0 || s.is_nan() { 1.0 } else { s }
    };
    let img = [
        o.paint_image_x_object,
        o.paint_inline_image_x_object,
        o.paint_image_mask_x_object,
        o.paint_image_x_object_repeat,
        o.paint_image_mask_x_object_repeat,
        o.paint_jpeg_x_object,
    ];
    // PAINT: (stroke, fill, eo, close)
    let paint = |op: i64| -> Option<(bool, bool, bool, bool)> {
        if op == o.stroke {
            Some((true, false, false, false))
        } else if op == o.close_stroke {
            Some((true, false, false, true))
        } else if op == o.fill {
            Some((false, true, false, false))
        } else if op == o.eo_fill {
            Some((false, true, true, false))
        } else if op == o.fill_stroke {
            Some((true, true, false, false))
        } else if op == o.eo_fill_stroke {
            Some((true, true, true, false))
        } else if op == o.close_fill_stroke {
            Some((true, true, false, true))
        } else if op == o.close_eo_fill_stroke {
            Some((true, true, true, true))
        } else {
            None
        }
    };
    for (i, &f) in fnv.iter().enumerate() {
        let a = args.get(i);
        if f == o.save {
            stack.push(st.clone());
        } else if f == o.restore {
            if let Some(s) = stack.pop() {
                st = s;
            }
        } else if f == o.transform && a.and_then(Value::as_array).is_some_and(|x| x.len() >= 6) {
            if let Some(k) = mat_of(a) {
                st.ctm = mul(&st.ctm, &k);
            }
        } else if f == o.paint_form_x_object_begin {
            stack.push(st.clone());
            if let Some(k) = mat_of(at(a, 0)) {
                st.ctm = mul(&st.ctm, &k);
            }
            st.base = st.ctm;
            if let Some(b) = at(a, 1).and_then(Value::as_array).filter(|b| b.len() >= 4)
                && st.clips.len() < MAX_CLIPS
            {
                let n: Vec<f64> = b.iter().map(to_number).collect();
                let c = st.ctm;
                let pts: Vec<Pt> = [[n[0], n[1]], [n[2], n[1]], [n[2], n[3]], [n[0], n[3]]]
                    .iter()
                    .map(|p| [c[0] * p[0] + c[2] * p[1] + c[4], c[1] * p[0] + c[3] * p[1] + c[5]])
                    .collect();
                if pts.iter().flatten().all(|v| v.is_finite()) && area2(&pts).abs() > 0.0 {
                    st.clips.push(Outline { pts, convex: true, approx: false });
                }
            }
        } else if f == o.paint_form_x_object_end {
            if let Some(s) = stack.pop() {
                st = s;
            }
        } else if f == o.clip || f == o.eo_clip {
            pending_clip = true;
        } else if f == o.set_fill_color_n {
            if at(a, 0).and_then(Value::as_str) == Some("Shading") {
                let obj = at(a, 1).and_then(Value::as_str).and_then(|id| (page.object)(id));
                let m2 = mat_of(at(a, 2)).map_or(st.base, |k| mul(&st.base, &k));
                let s = obj.as_ref().and_then(|ob| shading_of(ob, &m2));
                st.pat = Some(PatternRead {
                    color: s.as_ref().and_then(|s| s.stops.first().map(|x| x.1.clone())),
                    pattern: Pattern { families: None, step: Some(0.0), shading: s, cell: None },
                });
            } else {
                st.pat = Some(read_pattern(o, a, &st.base, &mut budget));
            }
        } else if f == o.shading_fill {
            if off != 0 {
                continue;
            }
            let obj = at(a, 0).and_then(Value::as_str).and_then(|id| (page.object)(id));
            let s = obj.as_ref().and_then(|ob| shading_of(ob, &st.ctm));
            let region = if s.is_some() { clip_region(&st.clips, w, h) } else { vec![] };
            let Some(s) = s.filter(|_| region.len() >= 3) else { continue };
            if shapes.len() >= max_shapes {
                truncated = true;
                continue;
            }
            let ops: Vec<PathOp> =
                region.iter().enumerate().map(|(k, p)| if k > 0 { PathOp::L(p[0], p[1]) } else { PathOp::M(p[0], p[1]) }).collect();
            shapes.push(Shape {
                stroke: None,
                fill: s.stops.first().map(|x| x.1.clone()),
                eo: false,
                lw: 0.0,
                shade: Some("sh"),
                pattern: Some(Pattern { families: None, step: Some(0.0), shading: Some(s), cell: None }),
                dash: None,
                subs: vec![Sub { closed: true, ops }],
            });
        } else if f == o.set_dash {
            let d: Vec<f64> = at(a, 0).map(nums).unwrap_or_default();
            st.dash =
                if !d.is_empty() && d.iter().all(|v| v.is_finite() && *v >= 0.0) && d.iter().sum::<f64>() > 0.0 { Some(d) } else { None };
        } else if f == o.set_line_width {
            st.lw = at(a, 0).map(to_number).filter(|v| v.is_finite()).unwrap_or(1.0);
        } else if f == o.set_stroke_rgb_color {
            if let Some(c) = a.and_then(color_of) {
                st.sc = c;
            }
        } else if f == o.set_fill_rgb_color {
            if let Some(c) = a.and_then(color_of) {
                st.fc = c;
            }
            st.pat = None;
        } else if f == o.begin_marked_content_props || f == o.begin_marked_content {
            let mut hide = false;
            if let Some(vis) = page.is_visible
                && f == o.begin_marked_content_props
                && at(a, 0).and_then(Value::as_str) == Some("OC")
                && let Some(p) = at(a, 1).filter(|p| p.is_object() || p.is_array())
            {
                hide = vis(p) == Some(false);
            }
            mc.push(hide);
            if hide {
                off += 1;
            }
        } else if f == o.end_marked_content {
            if mc.pop() == Some(true) {
                off -= 1;
            }
        } else if img.contains(&f) {
            if off != 0 {
                continue;
            }
            images += 1;
            let stencil = f == o.paint_image_mask_x_object || f == o.paint_image_mask_x_object_repeat;
            if stencil {
                masks += 1;
            } else if pics.len() < MAX_PICS {
                pics.push(Pic { m: st.ctm, r: at(a, 0).cloned(), repeat: f == o.paint_image_x_object_repeat, clips: st.clips.clone() });
            }
        } else if f == o.construct_path {
            let clip_next = pending_clip;
            pending_clip = false;
            let kind = at(a, 0).and_then(Value::as_i64).and_then(paint);
            let d = at(at(a, 1), 0).filter(|d| d.is_array());
            if off == 0
                && let (Some((s, fl, eo, z)), Some(d)) = (kind, d)
            {
                if shapes.len() >= max_shapes {
                    truncated = true;
                } else {
                    let mut subs = subpaths(&nums(d), &st.ctm);
                    if !subs.is_empty() {
                        if z {
                            for sub in subs.iter_mut() {
                                sub.closed = true;
                            }
                        }
                        let sk = scale_of(&st.ctm);
                        let fill =
                            if fl { Some(st.pat.as_ref().and_then(|p| p.color.clone()).unwrap_or_else(|| st.fc.clone())) } else { None };
                        shapes.push(Shape {
                            stroke: if s { Some(st.sc.clone()) } else { None },
                            fill,
                            eo,
                            lw: st.lw * sk,
                            pattern: if fl { st.pat.as_ref().map(|p| p.pattern.clone()) } else { None },
                            dash: if s { st.dash.as_ref().map(|d| d.iter().map(|v| v * sk).collect()) } else { None },
                            shade: None,
                            subs,
                        });
                    }
                }
            }
            if clip_next && st.clips.len() < MAX_CLIPS {
                let subs = d.map(|d| subpaths(&nums(d), &st.ctm)).unwrap_or_default();
                let oline = clip_outline(&subs);
                st.clips.push(oline);
            }
        }
    }
    // text
    let mut texts: Vec<Text> = Vec::new();
    for it in page.text_items {
        if texts.len() >= max_texts {
            truncated = true;
            break;
        }
        let Some(s) = it.get("str").and_then(Value::as_str) else { continue };
        let Some(t) = it.get("transform").and_then(Value::as_array).filter(|t| t.len() >= 6) else { continue };
        if js::trim(s).is_empty() {
            continue;
        }
        let t: Vec<f64> = t.iter().map(to_number).collect();
        let m = v;
        let (x, y) = (m[0] * t[4] + m[2] * t[5] + m[4], m[1] * t[4] + m[3] * t[5] + m[5]);
        let (vx, vy) = (m[0] * t[0] + m[2] * t[1], m[1] * t[0] + m[3] * t[1]);
        let hh = hypot(m[0] * t[2] + m[2] * t[3], m[1] * t[2] + m[3] * t[3]);
        if ![x, y, vx, vy, hh].iter().all(|q| q.is_finite()) || !(hh > 0.0) {
            continue;
        }
        let font = font_of(page.text_styles, it.get("fontName").unwrap_or(&Value::Null));
        let width = it.get("width").and_then(Value::as_f64).filter(|v| v.is_finite());
        texts.push(Text {
            s: js::slice16(s, 1000),
            font: if font.is_empty() { None } else { Some(font) },
            x,
            y,
            h: hh,
            rot: vy.jatan2(vx),
            w: width.map_or(0.0, |wd| wd.abs() * hypot(m[0], m[1])),
        });
    }
    // the pictures' pixels
    let mut pictures: Vec<Picture> = Vec::new();
    let mut pic_skipped = masks;
    for p in &pics {
        let cut = if !p.clips.is_empty() && p.m.iter().all(|v| v.is_finite()) { clip_picture(&p.m, &p.clips) } else { Clipped::All };
        if cut == Clipped::Hidden {
            pic_skipped += 1;
            continue;
        }
        let (clip, clip_approx) = match cut {
            Clipped::Part { pts, approx } => (Some(pts), approx),
            _ => (None, false),
        };
        let obj: Option<Value> = match &p.r {
            Some(r) if r.is_object() => Some(r.clone()),
            Some(Value::String(id)) => (page.object)(id),
            _ => None,
        };
        let num = |k: &str| -> f64 { obj.as_ref().and_then(|o| o.get(k)).map_or(f64::NAN, to_number) };
        let bmp = |k: &str| -> f64 { obj.as_ref().and_then(|o| o.get("bitmap")).and_then(|b| b.get(k)).map_or(f64::NAN, to_number) };
        let pick = |k: &str| {
            let n = num(k);
            if n.is_nan() || n == 0.0 { bmp(k) } else { n }
        };
        let (iw, ih) = (pick("width"), pick("height"));
        if obj.is_none() || !(iw > 0.0) || !(ih > 0.0) || iw * ih > MAX_PIC_PIXELS || !p.m.iter().all(|v| v.is_finite()) || p.repeat {
            pic_skipped += 1;
            continue;
        }
        let Some(ob) = &obj else { continue };
        if js::truthy(ob.get("bitmap")) {
            pictures.push(Picture { m: p.m, w: iw, h: ih, rgb: vec![], alpha: None, bitmap: true, clip_approx, clip });
            continue;
        }
        let kind = ob.get("kind").and_then(Value::as_i64);
        let n = (iw * ih) as usize;
        let d: Vec<u8> =
            ob.get("data").and_then(Value::as_array).map(|a| a.iter().map(|x| to_number(x) as u8).collect()).unwrap_or_default();
        let need = if kind == Some(1) { (iw / 8.0).ceil() as usize * ih as usize } else { n * if kind == Some(3) { 4 } else { 3 } };
        if ob.get("data").is_none_or(|x| !x.is_array()) || d.len() < need {
            pic_skipped += 1;
            continue;
        }
        let mut rgb = vec![0u8; n * 3];
        let mut alpha: Option<Vec<u8>> = None;
        match kind {
            Some(1) => {
                let rb = (iw / 8.0).ceil() as usize;
                let (wi, hi) = (iw as usize, ih as usize);
                let mut k = 0;
                for y in 0..hi {
                    for x in 0..wi {
                        let bit = d[y * rb + (x >> 3)] & (0x80 >> (x & 7)) != 0;
                        let val = if bit { 255 } else { 0 };
                        rgb[k * 3] = val;
                        rgb[k * 3 + 1] = val;
                        rgb[k * 3 + 2] = val;
                        k += 1;
                    }
                }
            }
            Some(2) => rgb.copy_from_slice(&d[..n * 3]),
            Some(3) => {
                let mut al = vec![0u8; n];
                let mut any = false;
                for k in 0..n {
                    rgb[k * 3] = d[k * 4];
                    rgb[k * 3 + 1] = d[k * 4 + 1];
                    rgb[k * 3 + 2] = d[k * 4 + 2];
                    al[k] = d[k * 4 + 3];
                    if al[k] != 255 {
                        any = true;
                    }
                }
                if any {
                    alpha = Some(al);
                }
            }
            _ => {
                pic_skipped += 1;
                continue;
            }
        }
        pictures.push(Picture { m: p.m, w: iw, h: ih, rgb, alpha, bitmap: false, clip_approx, clip });
    }
    PageVec { w, h, shapes, texts, images, pictures, pic_skipped, truncated }
}

const CURVE_STEPS: i32 = 8;
/// The page's lines flattened for snapping: segments [x1,y1,x2,y2,...] and, per segment, 0 straight / 1 chord of a curve (2 first, 4 last).
#[derive(Clone, Debug, PartialEq)]
pub struct Segments {
    pub segs: Vec<f64>,
    pub curve: Vec<u8>,
    pub n: usize,
}
pub fn segments_of(page: &PageVec, max_segs: usize) -> Segments {
    let mut segs: Vec<f64> = Vec::new();
    let mut curve: Vec<u8> = Vec::new();
    let mut push = |ax: f64, ay: f64, bx: f64, by: f64, fl: u8| {
        if curve.len() >= max_segs || (ax == bx && ay == by) {
            return;
        }
        segs.extend([ax, ay, bx, by]);
        curve.push(fl);
    };
    for sh in &page.shapes {
        if sh.shade.is_some() {
            continue; // an area shaded by `sh` has no drawn line to snap to
        }
        for sub in &sh.subs {
            let (mut px, mut py, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0);
            for op in &sub.ops {
                match op {
                    PathOp::M(x, y) => {
                        px = *x;
                        sx = *x;
                        py = *y;
                        sy = *y;
                    }
                    PathOp::L(x, y) => {
                        push(px, py, *x, *y, 0);
                        px = *x;
                        py = *y;
                    }
                    PathOp::C(a, b, c, d, e, f) => {
                        let (mut lx, mut ly) = (px, py);
                        for s in 1..=CURVE_STEPS {
                            let (x, y) = if s == CURVE_STEPS {
                                (*e, *f)
                            } else {
                                let p = bez([px, py], &[*a, *b, *c, *d, *e, *f], f64::from(s) / f64::from(CURVE_STEPS));
                                (p[0], p[1])
                            };
                            push(lx, ly, x, y, 1 | if s == 1 { 2 } else { 0 } | if s == CURVE_STEPS { 4 } else { 0 });
                            lx = x;
                            ly = y;
                        }
                        px = *e;
                        py = *f;
                    }
                }
            }
            if sub.closed {
                push(px, py, sx, sy, 0);
            }
        }
    }
    let n = curve.len();
    Segments { segs, curve, n }
}
