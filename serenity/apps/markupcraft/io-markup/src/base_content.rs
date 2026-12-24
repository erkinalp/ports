//! `base-content.js` of 0.16.0 (the reader's half, MRK-001): a page's own content (not markups) read as operator
//! objects. No DOM. ISO 32000 §8 (graphics), §9.4 (text objects), §8.10 (form XObjects).
//!
//! `edit_blocker(doc)` → `None | "encrypted" | "signed"` — files we never change (editing breaks a signature).
//! `read_page(doc, index)` → page content `PageContent`: `contents` (one `Content` per stream: the page's `/Contents`
//! streams joined, each one's byte range kept in `segments`, and every form XObject by its key `"<obj> <gen> R"`),
//! `objects` in painting order, `by_id`, `by_key`, `problems`, `fonts`.
//!
//! Objects are `{id, key, kind: path|clip|text|image|form|shading, where (Content key), first, last (op indices),
//! bbox [x0 y0 x1 y1] in page space, ctm, parent (the form object's id), …}`. `key` names the object in the ORIGINAL
//! content and stays the same however often it is edited ("12" = the page's op 12, "30/5" = op 5 of the form drawn
//! by the page's op 30). Paths also carry `paint`, `clip`, `d` (page-space M/L/C/Z), `lw` (page units),
//! `stroke_rgb`/`fill_rgb` (`#rrggbb` or `None` when the colour space is not a device one); text runs `font`,
//! `size`, `text`, `info` (base-fonts) and where the run sits on its line; pictures `name`, `inline`; forms `name`,
//! `ref`, `form`.
//!
//! Ported for MRK-001: `editBlocker`, `readPage`, `streamBytes`, `contentStreams`, `contentUseCounts`, `colorRgb`,
//! the matrix helpers (`I`, `mul`, `inv`, `apply`, `translate`, `scaleAbout`), `objectsOfKind`, `objectsIn`, and the
//! lexer/font prerequisites (`base_lex::parse_ops`, `base_fonts::font_info`). Still open for MRK-002 (base-content
//! 2/2): `objectRange`, `transformEdits`, `recolorEdits`, `deleteEdits`, `runAdvance`, `textEdits`, `objectEdits`,
//! `pathOpBytes`, `nameToken`, `textRun`, `applyEdits`, `appendContent` and the `applyEdits` path through the writer.
//! Spec gap: stream decoding uses this crate's writer-side decoder (Flate and unfiltered; pdf-lib also knows LZW,
//! ASCIIHex, ASCII85 and RunLength), so a content stream with another filter is reported as unreadable;
//! `parseOps` stops after a token budget rather than reading an unbounded hostile stream.

use crate::base_fonts::FontInfo;
use crate::base_lex::{Kind, LexProblem, Op, Parsed, Token, parse_ops};
use crate::libdoc::{LibDoc, Ref, decode_stream};
use crate::obj::{Dict, Obj, Stream};
use indexmap::IndexMap;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::rc::Rc;

/// Deepest form XObject nesting read (a hostile document cannot recurse without end).
pub const MAX_FORM_DEPTH: usize = 12;

/// A 2D affine matrix `[a b c d e f]` in row vector form: `p' = p × M`.
pub type Matrix = [f64; 6];
/// The identity matrix.
pub const I: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `mul(m, n)`.
pub fn mul(m: &Matrix, n: &Matrix) -> Matrix {
    [
        m[0] * n[0] + m[1] * n[2],
        m[0] * n[1] + m[1] * n[3],
        m[2] * n[0] + m[3] * n[2],
        m[2] * n[1] + m[3] * n[3],
        m[4] * n[0] + m[5] * n[2] + n[4],
        m[4] * n[1] + m[5] * n[3] + n[5],
    ]
}

/// `inv(m)` — `None` when the determinant is zero.
pub fn inv(m: &Matrix) -> Option<Matrix> {
    let det = m[0] * m[3] - m[1] * m[2];
    if det == 0.0 {
        return None;
    }
    Some([m[3] / det, -m[1] / det, -m[2] / det, m[0] / det, (m[2] * m[5] - m[3] * m[4]) / det, (m[1] * m[4] - m[0] * m[5]) / det])
}

/// `apply(m, x, y)`.
pub fn apply(m: &Matrix, x: f64, y: f64) -> [f64; 2] {
    [x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5]]
}

/// `translate(dx, dy)`.
pub fn translate(dx: f64, dy: f64) -> Matrix {
    [1.0, 0.0, 0.0, 1.0, dx, dy]
}

/// Scale by `sx`, `sy` about `(cx, cy)`.
pub fn scale_about(sx: f64, sy: f64, cx: f64, cy: f64) -> Matrix {
    [sx, 0.0, 0.0, sy, cx - sx * cx, cy - sy * cy]
}

fn meet(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

fn grow(bb: &mut [f64; 4], x: f64, y: f64) {
    if x < bb[0] {
        bb[0] = x;
    }
    if y < bb[1] {
        bb[1] = y;
    }
    if x > bb[2] {
        bb[2] = x;
    }
    if y > bb[3] {
        bb[3] = y;
    }
}

fn empty_box() -> [f64; 4] {
    [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY]
}

fn ref_key(r: Ref) -> String {
    format!("{} {} R", r.0, r.1)
}

/// A stream's decoded bytes (`None` when a filter can't be read).
pub fn stream_bytes(doc: &LibDoc, stream: &Obj) -> Option<Vec<u8>> {
    match doc.lookup(stream) {
        Obj::Stream(s) => decode_stream(s),
        _ => None,
    }
}

/// One `/Contents` entry: its reference (a direct stream has none) and its stream object.
#[derive(Debug, Clone)]
pub struct StreamPart {
    pub reference: Option<Ref>,
    pub stream: Obj,
}

/// The page's `/Contents` → `[{ref, stream}]` (a direct stream has `ref: None`).
pub fn content_streams(doc: &LibDoc, node: &Dict) -> Vec<StreamPart> {
    let Some(raw) = node.get("Contents") else { return Vec::new() };
    if matches!(raw, Obj::Null) {
        return Vec::new();
    }
    let mut list = Vec::new();
    let mut one = |x: &Obj| {
        if let Some(r) = x.as_ref() {
            list.push(StreamPart { reference: Some(r), stream: doc.lookup(x).clone() });
        } else if !matches!(x, Obj::Null) {
            list.push(StreamPart { reference: None, stream: x.clone() });
        }
    };
    let res = match raw {
        Obj::Ref(..) => doc.lookup(raw),
        x => x,
    };
    if let Obj::Arr(items) = res {
        for x in items {
            one(x);
        }
    } else {
        one(raw);
    }
    list
}

/// How often each stream object is used as page content, across the document (shared streams are copied before an
/// edit).
pub fn content_use_counts(doc: &LibDoc) -> HashMap<String, usize> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for page_ref in doc.pages() {
        let Some(page) = doc.get(page_ref).and_then(Obj::as_dict) else { continue };
        for p in content_streams(doc, page) {
            if let Some(r) = p.reference {
                *counts.entry(ref_key(r)).or_insert(0) += 1;
            }
        }
    }
    counts
}

/// `editBlocker(lib, doc)` → `None | Some("encrypted") | Some("signed")`.
pub fn edit_blocker(doc: &LibDoc) -> Option<&'static str> {
    if doc.is_encrypted() {
        return Some("encrypted");
    }
    let cat = doc.root.as_ref().map(|r| doc.lookup(r)).and_then(Obj::as_dict);
    let cat = cat?;
    if cat.has("Perms") {
        return Some("signed");
    }
    let form = cat.get("AcroForm").map(|o| doc.lookup(o)).and_then(Obj::as_dict);
    if let Some(form) = form {
        if let Some(Obj::Num(n)) = form.get("SigFlags").map(|o| doc.lookup(o)) {
            if (crate::base_lex::to_i64(*n) & 1) != 0 {
                return Some("signed");
            }
        }
        let fields = form.get("Fields").map(|o| doc.lookup(o)).and_then(Obj::as_arr).map(|a| a.to_vec()).unwrap_or_default();
        let mut stack: Vec<Obj> = fields;
        let mut guard = 0usize;
        while !stack.is_empty() && guard < 10_000 {
            guard += 1;
            let Some(entry) = stack.pop() else { break };
            let f = doc.lookup(&entry);
            let Obj::Dict(fd) = f else { continue };
            let is_sig = matches!(fd.get("FT").map(|o| doc.lookup(o)), Some(Obj::Name(n)) if n == "Sig");
            if is_sig && fd.get("V").is_some() {
                return Some("signed");
            }
            if let Some(Obj::Arr(kids)) = fd.get("Kids").map(|o| doc.lookup(o)) {
                stack.extend(kids.iter().cloned());
            }
        }
    }
    None
}

/// A device colour operator → `#rrggbb` (`None` for other colour spaces: shown as "as in the file").
pub fn color_rgb(op: &str, a: &[f64]) -> Option<String> {
    let h = |v: f64| -> String {
        if v.is_nan() {
            return "NaN".into();
        }
        let c = v.clamp(0.0, 1.0);
        let r = (c * 255.0).round();
        format!("{:02x}", crate::base_lex::to_i64(r))
    };
    match op {
        "g" | "G" if a.len() == 1 => Some(format!("#{0}{0}{0}", h(a[0]))),
        "rg" | "RG" if a.len() == 3 => Some(format!("#{}{}{}", h(a[0]), h(a[1]), h(a[2]))),
        "k" | "K" if a.len() == 4 => {
            let k = 1.0 - a[3];
            Some(format!("#{}{}{}", h((1.0 - a[0]) * k), h((1.0 - a[1]) * k), h((1.0 - a[2]) * k)))
        }
        "sc" | "scn" | "SC" | "SCN" if a.len() == 3 && a.iter().all(|v| v.is_finite()) => {
            Some(format!("#{}{}{}", h(a[0]), h(a[1]), h(a[2])))
        }
        "sc" | "scn" | "SC" | "SCN" if a.len() == 1 && a[0].is_finite() => Some(format!("#{0}{0}{0}", h(a[0]))),
        _ => None,
    }
}

/// An object's kind (`path|clip|text|image|form|shading`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    Path,
    Clip,
    Text,
    Image,
    Form,
    Shading,
}

impl ObjectKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ObjectKind::Path => "path",
            ObjectKind::Clip => "clip",
            ObjectKind::Text => "text",
            ObjectKind::Image => "image",
            ObjectKind::Form => "form",
            ObjectKind::Shading => "shading",
        }
    }
}

/// A path-space segment in page space.
#[derive(Debug, Clone, PartialEq)]
pub enum PathSeg {
    Move(f64, f64),
    Line(f64, f64),
    Curve(f64, f64, f64, f64, f64, f64),
    Close,
}

/// A colour setting operator and its op index.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorState {
    pub op: String,
    pub i: usize,
}

/// One object of a page's content in painting order.
#[derive(Debug, Clone)]
pub struct ContentObject {
    pub id: usize,
    pub key: String,
    pub kind: ObjectKind,
    pub where_key: String,
    pub first: usize,
    pub last: usize,
    pub bbox: [f64; 4],
    pub ctm: Matrix,
    pub parent: Option<usize>,
    pub clip_box: Option<[f64; 4]>,
    // path / clip
    pub paint: Option<String>,
    pub clip: Option<String>,
    pub d: Vec<PathSeg>,
    pub lw: f64,
    pub user_lw: f64,
    pub stroke: Option<ColorState>,
    pub fill: Option<ColorState>,
    pub stroke_rgb: Option<String>,
    pub fill_rgb: Option<String>,
    pub even_odd: bool,
    pub in_text: bool,
    // text
    pub font: Option<String>,
    pub size: f64,
    pub info: Option<Rc<FontInfo>>,
    pub text: String,
    pub tm: Matrix,
    pub tlm: Matrix,
    pub start_x: f64,
    pub adv: f64,
    pub tc: f64,
    pub tw: f64,
    pub th: f64,
    // image / form
    pub inline: bool,
    pub name: Option<String>,
    pub reference: Option<Ref>,
    pub form: Option<String>,
}

/// A damaged-stream or reader oddity.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub at: Option<usize>,
    pub what: String,
    pub where_key: Option<String>,
}

/// One byte range of the page's `/Contents` in the joined bytes.
#[derive(Debug, Clone)]
pub struct Segment {
    pub reference: Option<Ref>,
    pub s: usize,
    pub e: usize,
    pub raw: Stream,
}

/// One content stream: the page's joined `/Contents`, or a form XObject's.
#[derive(Debug, Clone)]
pub struct Content {
    pub key: String,
    pub bytes: Vec<u8>,
    pub ops: Vec<Op>,
    pub problems: Vec<LexProblem>,
    pub tail: Vec<Token>,
    /// the page's stream ranges (empty for a form)
    pub segments: Vec<Segment>,
    /// the resources dictionary in force (the form's own or the parent's)
    pub resources: Option<Dict>,
    pub depth: usize,
    /// how many times a form is drawn
    pub uses: usize,
    /// a form XObject's reference (a direct form has none)
    pub reference: Option<Ref>,
    /// a form XObject's raw stream (a page's is in its segments)
    pub raw: Option<Stream>,
}

/// A page's content as `readPage` returns it.
#[derive(Debug, Clone)]
pub struct PageContent {
    pub index: usize,
    pub page: Ref,
    pub contents: IndexMap<String, Content>,
    pub objects: Vec<ContentObject>,
    pub by_id: HashMap<usize, usize>,
    pub by_key: IndexMap<String, usize>,
    pub problems: Vec<Problem>,
    pub fonts: IndexMap<String, Option<Rc<FontInfo>>>,
}

#[derive(Debug, Clone)]
struct State {
    ctm: Matrix,
    lw: f64,
    stroke: Option<ColorState>,
    fill: Option<ColorState>,
    stroke_rgb: Option<String>,
    fill_rgb: Option<String>,
    font: Option<String>,
    size: f64,
    tc: f64,
    tw: f64,
    th: f64,
    tl: f64,
    rise: f64,
    clip_box: Option<[f64; 4]>,
    fi: Option<Rc<FontInfo>>,
}

#[derive(Debug, Clone)]
struct PathBuild {
    first: usize,
    bbox: [f64; 4],
    d: Vec<PathSeg>,
    cur: [f64; 2],
    start: [f64; 2],
    clip: Option<String>,
}

fn scale_of(m: &Matrix) -> f64 {
    let v = (m[0] * m[3] - m[1] * m[2]).abs().sqrt();
    if v == 0.0 || v.is_nan() { 1.0 } else { v }
}

struct Reader<'a> {
    doc: &'a LibDoc,
    next_id: usize,
    objects: Vec<ContentObject>,
    by_id: HashMap<usize, usize>,
    by_key: IndexMap<String, usize>,
    problems: Vec<Problem>,
    fonts: IndexMap<String, Option<Rc<FontInfo>>>,
    contents: IndexMap<String, Content>,
}

impl<'a> Reader<'a> {
    fn push(&mut self, mut o: ContentObject, cur_clip: Option<[f64; 4]>) -> usize {
        if o.kind != ObjectKind::Clip {
            if let Some(c) = cur_clip {
                o.clip_box = Some(c);
            }
        }
        let idx = self.objects.len();
        self.by_id.insert(o.id, idx);
        self.by_key.insert(o.key.clone(), idx);
        self.objects.push(o);
        idx
    }

    fn lookup_owned(&self, d: Option<&Dict>, k: &str) -> Option<Obj> {
        let v = d?.get(k)?;
        Some(self.doc.lookup(v).clone())
    }

    fn nums(&self, o: Option<&Obj>) -> Option<Vec<f64>> {
        let o = self.doc.lookup(o?);
        let Obj::Arr(items) = o else { return None };
        Some(
            items
                .iter()
                .map(|x| match self.doc.lookup(x) {
                    Obj::Num(v) => *v,
                    _ => 0.0,
                })
                .collect(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn make_object(
        &self,
        kind: ObjectKind,
        key: String,
        where_key: &str,
        first: usize,
        last: usize,
        bbox: [f64; 4],
        ctm: Matrix,
        parent: Option<usize>,
    ) -> ContentObject {
        ContentObject {
            id: self.next_id,
            key,
            kind,
            where_key: where_key.to_string(),
            first,
            last,
            bbox,
            ctm,
            parent,
            clip_box: None,
            paint: None,
            clip: None,
            d: Vec::new(),
            lw: 1.0,
            user_lw: 1.0,
            stroke: None,
            fill: None,
            stroke_rgb: None,
            fill_rgb: None,
            even_odd: false,
            in_text: false,
            font: None,
            size: 0.0,
            info: None,
            text: String::new(),
            tm: I,
            tlm: I,
            start_x: 0.0,
            adv: 0.0,
            tc: 0.0,
            tw: 0.0,
            th: 1.0,
            inline: false,
            name: None,
            reference: None,
            form: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn walk(
        &mut self,
        content_key: &str,
        ctm0: Matrix,
        depth: usize,
        parent_id: Option<usize>,
        parent_key: Option<String>,
        parent_clip: Option<[f64; 4]>,
        seen: &[String],
    ) {
        if let Some(c) = self.contents.get_mut(content_key) {
            c.depth = c.depth.max(depth);
        }
        let Some(content) = self.contents.get(content_key).cloned() else { return };
        let ops = content.ops;
        let res = content.resources.clone();
        let key_of = |i: usize| -> String {
            match &parent_key {
                Some(pk) => format!("{pk}/{i}"),
                None => i.to_string(),
            }
        };
        let parent = parent_id;
        let mut st = State {
            ctm: ctm0,
            lw: 1.0,
            stroke: None,
            fill: None,
            stroke_rgb: Some("#000000".into()),
            fill_rgb: Some("#000000".into()),
            font: None,
            size: 0.0,
            tc: 0.0,
            tw: 0.0,
            th: 1.0,
            tl: 0.0,
            rise: 0.0,
            clip_box: parent_clip,
            fi: None,
        };
        let mut stack: Vec<State> = Vec::new();
        let mut tm = I;
        let mut tlm = I;
        let mut tx = 0.0f64;
        let mut path: Option<PathBuild> = None;
        let mut in_text = false;
        let num_args = |o: &Op| -> Vec<f64> {
            o.args
                .iter()
                .map(|a| match &a.kind {
                    Kind::Num(v) => *v,
                    _ => f64::NAN,
                })
                .collect()
        };
        for (i, o) in ops.iter().enumerate() {
            let a = num_args(o);
            let cur_clip = st.clip_box;
            match o.op.as_str() {
                "q" => stack.push(st.clone()),
                "Q" => {
                    if let Some(s) = stack.pop() {
                        st = s;
                    }
                }
                "cm" => {
                    if a.len() == 6 && a.iter().all(|v| v.is_finite()) {
                        st.ctm = mul(&[a[0], a[1], a[2], a[3], a[4], a[5]], &st.ctm);
                    }
                }
                "w" => st.lw = a.first().copied().unwrap_or(f64::NAN),
                "G" | "RG" | "K" | "SC" | "SCN" | "CS" => {
                    st.stroke = Some(ColorState { op: o.op.clone(), i });
                    st.stroke_rgb = color_rgb(&o.op, &a);
                }
                "g" | "rg" | "k" | "sc" | "scn" | "cs" => {
                    st.fill = Some(ColorState { op: o.op.clone(), i });
                    st.fill_rgb = color_rgb(&o.op, &a);
                }
                "m" | "l" | "c" | "v" | "y" | "re" => {
                    let pb = path.get_or_insert_with(|| PathBuild {
                        first: i,
                        bbox: empty_box(),
                        d: Vec::new(),
                        cur: [0.0, 0.0],
                        start: [0.0, 0.0],
                        clip: None,
                    });
                    let g = |bb: &mut [f64; 4], x: f64, y: f64| -> [f64; 2] {
                        let [px, py] = apply(&st.ctm, x, y);
                        grow(bb, px, py);
                        [px, py]
                    };
                    let op = o.op.as_str();
                    if op == "re" {
                        let x = a.first().copied().unwrap_or(f64::NAN);
                        let y = a.get(1).copied().unwrap_or(f64::NAN);
                        let w = a.get(2).copied().unwrap_or(f64::NAN);
                        let h = a.get(3).copied().unwrap_or(f64::NAN);
                        let p0 = g(&mut pb.bbox, x, y);
                        let p1 = g(&mut pb.bbox, x + w, y);
                        let p2 = g(&mut pb.bbox, x + w, y + h);
                        let p3 = g(&mut pb.bbox, x, y + h);
                        pb.d.push(PathSeg::Move(p0[0], p0[1]));
                        pb.d.push(PathSeg::Line(p1[0], p1[1]));
                        pb.d.push(PathSeg::Line(p2[0], p2[1]));
                        pb.d.push(PathSeg::Line(p3[0], p3[1]));
                        pb.d.push(PathSeg::Close);
                        pb.cur = [x, y];
                        pb.start = [x, y];
                    } else if op == "m" {
                        let p = g(&mut pb.bbox, a.first().copied().unwrap_or(f64::NAN), a.get(1).copied().unwrap_or(f64::NAN));
                        pb.d.push(PathSeg::Move(p[0], p[1]));
                        pb.cur = [a.first().copied().unwrap_or(f64::NAN), a.get(1).copied().unwrap_or(f64::NAN)];
                        pb.start = pb.cur;
                    } else if op == "l" {
                        let p = g(&mut pb.bbox, a.first().copied().unwrap_or(f64::NAN), a.get(1).copied().unwrap_or(f64::NAN));
                        pb.d.push(PathSeg::Line(p[0], p[1]));
                        pb.cur = [a.first().copied().unwrap_or(f64::NAN), a.get(1).copied().unwrap_or(f64::NAN)];
                    } else if op == "c" {
                        let q1 = g(&mut pb.bbox, a.first().copied().unwrap_or(f64::NAN), a.get(1).copied().unwrap_or(f64::NAN));
                        let q2 = g(&mut pb.bbox, a.get(2).copied().unwrap_or(f64::NAN), a.get(3).copied().unwrap_or(f64::NAN));
                        let q3 = g(&mut pb.bbox, a.get(4).copied().unwrap_or(f64::NAN), a.get(5).copied().unwrap_or(f64::NAN));
                        pb.d.push(PathSeg::Curve(q1[0], q1[1], q2[0], q2[1], q3[0], q3[1]));
                        pb.cur = [a.get(4).copied().unwrap_or(f64::NAN), a.get(5).copied().unwrap_or(f64::NAN)];
                    } else if op == "v" {
                        let c0 = pb.cur;
                        let q2 = g(&mut pb.bbox, a.first().copied().unwrap_or(f64::NAN), a.get(1).copied().unwrap_or(f64::NAN));
                        let q3 = g(&mut pb.bbox, a.get(2).copied().unwrap_or(f64::NAN), a.get(3).copied().unwrap_or(f64::NAN));
                        let c0p = g(&mut pb.bbox, c0[0], c0[1]);
                        pb.d.push(PathSeg::Curve(c0p[0], c0p[1], q2[0], q2[1], q3[0], q3[1]));
                        pb.cur = [a.get(2).copied().unwrap_or(f64::NAN), a.get(3).copied().unwrap_or(f64::NAN)];
                    } else {
                        let q1 = g(&mut pb.bbox, a.first().copied().unwrap_or(f64::NAN), a.get(1).copied().unwrap_or(f64::NAN));
                        let q2 = g(&mut pb.bbox, a.get(2).copied().unwrap_or(f64::NAN), a.get(3).copied().unwrap_or(f64::NAN));
                        pb.d.push(PathSeg::Curve(q1[0], q1[1], q2[0], q2[1], q2[0], q2[1]));
                        pb.cur = [a.get(2).copied().unwrap_or(f64::NAN), a.get(3).copied().unwrap_or(f64::NAN)];
                    }
                }
                "h" => {
                    if let Some(pb) = path.as_mut() {
                        pb.d.push(PathSeg::Close);
                        pb.cur = pb.start;
                    }
                }
                "W" | "W*" => {
                    if let Some(pb) = path.as_mut() {
                        pb.clip = Some(o.op.clone());
                    }
                }
                "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "n" => {
                    if let Some(pb) = path.take() {
                        let first_ch = o.op.as_bytes().first().copied().unwrap_or(b' ');
                        let strokes = matches!(first_ch, b'S' | b's' | b'B' | b'b');
                        let fills = matches!(first_ch, b'f' | b'F' | b'B' | b'b');
                        let even_odd = o.op.ends_with('*');
                        if o.op != "n" || pb.clip.is_none() {
                            let mut obj =
                                self.make_object(ObjectKind::Path, key_of(pb.first), content_key, pb.first, i, pb.bbox, st.ctm, parent);
                            obj.paint = Some(o.op.clone());
                            obj.clip = pb.clip.clone();
                            obj.d = pb.d.clone();
                            obj.lw = st.lw * scale_of(&st.ctm);
                            obj.user_lw = st.lw;
                            obj.stroke = st.stroke.clone();
                            obj.fill = st.fill.clone();
                            obj.stroke_rgb = if strokes { st.stroke_rgb.clone() } else { None };
                            obj.fill_rgb = if fills { st.fill_rgb.clone() } else { None };
                            obj.even_odd = even_odd;
                            obj.in_text = in_text;
                            obj.id = self.next_id;
                            self.next_id += 1;
                            self.push(obj, cur_clip);
                        } else {
                            let mut obj =
                                self.make_object(ObjectKind::Clip, key_of(pb.first), content_key, pb.first, i, pb.bbox, st.ctm, parent);
                            obj.clip = pb.clip.clone();
                            obj.d = pb.d.clone();
                            obj.id = self.next_id;
                            self.next_id += 1;
                            self.push(obj, cur_clip);
                        }
                        if let Some(c) = &pb.clip {
                            let _ = c;
                            st.clip_box = Some(match st.clip_box {
                                Some(b) => meet(b, pb.bbox),
                                None => pb.bbox,
                            });
                        }
                    }
                }
                "BT" => {
                    in_text = true;
                    tm = I;
                    tlm = I;
                    tx = 0.0;
                }
                "ET" => in_text = false,
                "Tf" => {
                    st.font = o.args.first().and_then(Token::as_name).map(str::to_string);
                    st.size = a.get(1).copied().unwrap_or(f64::NAN);
                    st.fi = match st.font.clone() {
                        Some(n) => self.font_for_owned(res.clone(), &n),
                        None => None,
                    };
                }
                "Tc" => st.tc = a.first().copied().unwrap_or(f64::NAN),
                "Tw" => st.tw = a.first().copied().unwrap_or(f64::NAN),
                "Tz" => st.th = a.first().copied().unwrap_or(f64::NAN) / 100.0,
                "TL" => st.tl = a.first().copied().unwrap_or(f64::NAN),
                "Ts" => st.rise = a.first().copied().unwrap_or(f64::NAN),
                "Td" => {
                    tlm = mul(&translate(a.first().copied().unwrap_or(f64::NAN), a.get(1).copied().unwrap_or(f64::NAN)), &tlm);
                    tm = tlm;
                    tx = 0.0;
                }
                "TD" => {
                    st.tl = -a.get(1).copied().unwrap_or(f64::NAN);
                    tlm = mul(&translate(a.first().copied().unwrap_or(f64::NAN), a.get(1).copied().unwrap_or(f64::NAN)), &tlm);
                    tm = tlm;
                    tx = 0.0;
                }
                "Tm" => {
                    if a.len() == 6 {
                        let m = [a[0], a[1], a[2], a[3], a[4], a[5]];
                        tlm = m;
                        tm = m;
                        tx = 0.0;
                    }
                }
                "T*" => {
                    tlm = mul(&translate(0.0, -st.tl), &tlm);
                    tm = tlm;
                    tx = 0.0;
                }
                "'" | "\"" | "Tj" | "TJ" => {
                    if o.op == "'" || o.op == "\"" {
                        if o.op == "\"" {
                            st.tw = a.first().copied().unwrap_or(f64::NAN);
                            st.tc = a.get(1).copied().unwrap_or(f64::NAN);
                        }
                        tlm = mul(&translate(0.0, -st.tl), &tlm);
                        tm = tlm;
                        tx = 0.0;
                    }
                    let fi = st.fi.clone();
                    let items: Vec<Token> = if o.op == "TJ" {
                        match o.args.first().map(|t| &t.kind) {
                            Some(Kind::Arr(items)) => items.clone(),
                            _ => Vec::new(),
                        }
                    } else {
                        o.args.last().cloned().into_iter().collect()
                    };
                    let m0 = mul(&tm, &st.ctm);
                    let mut bb = empty_box();
                    let mut x = 0.0f64;
                    let mut text = String::new();
                    let asc = 0.9 * st.size;
                    let desc = -0.22 * st.size;
                    for it in &items {
                        match &it.kind {
                            Kind::Num(v) => {
                                x -= v / 1000.0 * st.size * st.th;
                                continue;
                            }
                            Kind::Str(_) | Kind::Hex(_) => {}
                            _ => continue,
                        }
                        let bytes = it.string_bytes().unwrap_or(&[]);
                        if let Some(f) = &fi {
                            f.seen(bytes);
                        }
                        let codes: Vec<u32> = match &fi {
                            Some(f) => f.codes(bytes),
                            None => bytes.iter().map(|b| u32::from(*b)).collect(),
                        };
                        let x0 = x;
                        for c in &codes {
                            let w0 = match &fi {
                                Some(f) => f.width(*c),
                                None => 500.0,
                            } / 1000.0;
                            let word = if codes.len() == bytes.len() && *c == 32 { st.tw } else { 0.0 };
                            x += (w0 * st.size + st.tc + word) * st.th;
                        }
                        match &fi {
                            Some(f) => text.push_str(&f.text(bytes)),
                            None => text.extend(bytes.iter().map(|b| char::from(*b))),
                        }
                        for (px, py) in [(x0, desc + st.rise), (x, desc + st.rise), (x0, asc + st.rise), (x, asc + st.rise)] {
                            let [qx, qy] = apply(&m0, px, py);
                            grow(&mut bb, qx, qy);
                        }
                    }
                    tm = mul(&translate(x, 0.0), &tm);
                    let mut obj = self.make_object(ObjectKind::Text, key_of(i), content_key, i, i, bb, st.ctm, parent);
                    obj.id = self.next_id;
                    self.next_id += 1;
                    obj.font = st.font.clone();
                    obj.size = st.size;
                    obj.info = fi;
                    obj.text = text;
                    obj.tm = m0;
                    obj.tlm = tlm;
                    obj.start_x = tx;
                    obj.adv = x;
                    obj.tc = st.tc;
                    obj.tw = st.tw;
                    obj.th = st.th;
                    obj.fill_rgb = st.fill_rgb.clone();
                    self.push(obj, cur_clip);
                    tx += x;
                }
                "BI" => {
                    let mut bb = empty_box();
                    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                        let [px, py] = apply(&st.ctm, x, y);
                        grow(&mut bb, px, py);
                    }
                    let mut obj = self.make_object(ObjectKind::Image, key_of(i), content_key, i, i, bb, st.ctm, parent);
                    obj.id = self.next_id;
                    self.next_id += 1;
                    obj.inline = true;
                    self.push(obj, cur_clip);
                }
                "sh" => {
                    let mut obj = self.make_object(
                        ObjectKind::Shading,
                        key_of(i),
                        content_key,
                        i,
                        i,
                        [f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY],
                        st.ctm,
                        parent,
                    );
                    obj.id = self.next_id;
                    self.next_id += 1;
                    self.push(obj, cur_clip);
                }
                "Do" => {
                    let name = o.args.first().and_then(Token::as_name).map(str::to_string);
                    let Some(name_s) = name.clone() else {
                        // PDFName.of(undefined) would throw in the JS; here the XObject simply isn't found
                        self.problems.push(Problem { at: None, what: "missing XObject ".to_string() + "", where_key: None });
                        continue;
                    };
                    let xd = match self.lookup_owned(res.as_ref(), "XObject") {
                        Some(Obj::Dict(d)) => Some(d),
                        _ => None,
                    };
                    let raw_ref = xd.as_ref().and_then(|d| d.get(&name_s)).cloned();
                    let xo = raw_ref.as_ref().map(|r| self.doc.lookup(r));
                    let xo_stream = match xo {
                        Some(Obj::Stream(s)) => s.as_ref().clone(),
                        _ => {
                            self.problems.push(Problem { at: None, what: format!("missing XObject {name_s}"), where_key: None });
                            continue;
                        }
                    };
                    let sub = match self.lookup_owned(Some(&xo_stream.dict), "Subtype") {
                        Some(Obj::Name(n)) => n,
                        _ => String::new(),
                    };
                    if sub == "Image" {
                        let mut bb = empty_box();
                        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                            let [px, py] = apply(&st.ctm, x, y);
                            grow(&mut bb, px, py);
                        }
                        let mut obj = self.make_object(ObjectKind::Image, key_of(i), content_key, i, i, bb, st.ctm, parent);
                        obj.id = self.next_id;
                        self.next_id += 1;
                        obj.name = Some(name_s);
                        obj.reference = raw_ref.as_ref().and_then(Obj::as_ref);
                        self.push(obj, cur_clip);
                    } else if sub == "Form" {
                        let ref_r = raw_ref.as_ref().and_then(Obj::as_ref);
                        let key = match ref_r {
                            Some(r) => ref_key(r),
                            None => format!("direct:{content_key}:{i}"),
                        };
                        let mat_obj = self.lookup_owned(Some(&xo_stream.dict), "Matrix");
                        let matrix = self
                            .nums(mat_obj.as_ref())
                            .map(|v| {
                                let mut m = I;
                                for (k, x) in v.iter().take(6).enumerate() {
                                    m[k] = *x;
                                }
                                m
                            })
                            .unwrap_or(I);
                        let ctm = mul(&matrix, &st.ctm);
                        let bbox_obj = self.lookup_owned(Some(&xo_stream.dict), "BBox");
                        let bbox_vals = self.nums(bbox_obj.as_ref()).unwrap_or_else(|| vec![0.0, 0.0, 0.0, 0.0]);
                        let bx = |k: usize| bbox_vals.get(k).copied().unwrap_or(0.0);
                        let mut bb = empty_box();
                        for (x, y) in [(bx(0), bx(1)), (bx(2), bx(1)), (bx(0), bx(3)), (bx(2), bx(3))] {
                            let [px, py] = apply(&ctm, x, y);
                            grow(&mut bb, px, py);
                        }
                        let fkey = key_of(i);
                        let mut fobj = self.make_object(ObjectKind::Form, fkey.clone(), content_key, i, i, bb, st.ctm, parent);
                        fobj.id = self.next_id;
                        self.next_id += 1;
                        fobj.name = Some(name_s.clone());
                        fobj.reference = ref_r;
                        fobj.form = Some(key.clone());
                        let fobj_idx = self.push(fobj, cur_clip);
                        let fobj_clip = self.objects.get(fobj_idx).and_then(|o| o.clip_box);
                        let fobj_id = self.objects.get(fobj_idx).map(|o| o.id);
                        if depth >= MAX_FORM_DEPTH || seen.iter().any(|s| s == &key) {
                            self.problems.push(Problem {
                                at: None,
                                what: format!("form XObject nested too deep or in a loop: {name_s}"),
                                where_key: None,
                            });
                            continue;
                        }
                        if !self.contents.contains_key(&key) {
                            let Some(bytes) = stream_bytes(self.doc, &Obj::Stream(Box::new(xo_stream.clone()))) else {
                                self.problems.push(Problem {
                                    at: None,
                                    what: format!("unreadable form XObject {name_s}"),
                                    where_key: None,
                                });
                                continue;
                            };
                            let parsed: Parsed = parse_ops(&bytes, bytes.len());
                            let fres = match self.lookup_owned(Some(&xo_stream.dict), "Resources") {
                                Some(Obj::Dict(d)) => Some(d),
                                _ => res.clone(),
                            };
                            self.contents.insert(
                                key.clone(),
                                Content {
                                    key: key.clone(),
                                    bytes,
                                    ops: parsed.ops,
                                    problems: parsed.problems,
                                    tail: parsed.tail,
                                    segments: Vec::new(),
                                    resources: fres,
                                    depth: 0,
                                    uses: 0,
                                    reference: ref_r,
                                    raw: Some(xo_stream.clone()),
                                },
                            );
                        }
                        if let Some(c) = self.contents.get_mut(&key) {
                            c.uses += 1;
                        }
                        let mut new_seen = seen.to_vec();
                        new_seen.push(key.clone());
                        self.walk(&key, ctm, depth + 1, fobj_id, Some(fkey), fobj_clip, &new_seen);
                    }
                    // other Subtypes: nothing (PS/other XObjects do not paint page content)
                }
                _ => {}
            }
        }
    }

    /// `fontFor(resources, name)` with an owned resources dict (the walk's `res` clone).
    fn font_for_owned(&mut self, resources: Option<Dict>, name: &str) -> Option<Rc<FontInfo>> {
        // The lookup borrows the owned copy; resolve to owned data before calling the doc-based font reader.
        let font_res = resources.as_ref().and_then(|r| r.get("Font")).map(|o| self.doc.lookup(o));
        let font_dict = match font_res {
            Some(Obj::Dict(d)) => d.clone(),
            _ => return None,
        };
        let fd_obj = font_dict.get(name).map(|o| self.doc.lookup(o));
        let Obj::Dict(fd) = fd_obj? else { return None };
        let fd = fd.clone();
        let key = font_dict.get(name).and_then(Obj::as_ref).map(ref_key);
        if let Some(k) = &key {
            if let Some(cached) = self.fonts.get(k) {
                return cached.clone();
            }
        }
        let mut fi = crate::base_fonts::font_info(self.doc, &fd);
        fi.res_name = name.to_string();
        let fi = Rc::new(fi);
        if let Some(k) = key {
            self.fonts.insert(k, Some(fi.clone()));
        }
        Some(fi)
    }
}

/// `readPage(lib, doc, index)`: a page's content read into Contents and operator objects.
pub fn read_page(doc: &LibDoc, index: usize) -> Result<PageContent, String> {
    let page_ref = match doc.pages().get(index) {
        Some(r) => *r,
        None => return Err(format!("no page {index}")),
    };
    let page_dict = match doc.get(page_ref).and_then(Obj::as_dict) {
        Some(d) => d,
        None => return Err(format!("page {index} is not a dictionary")),
    };
    let mut reader = Reader {
        doc,
        next_id: 1,
        objects: Vec::new(),
        by_id: HashMap::new(),
        by_key: IndexMap::new(),
        problems: Vec::new(),
        fonts: IndexMap::new(),
        contents: IndexMap::new(),
    };

    // the page's streams, joined with a newline between them (tokens never span streams, §7.8.2)
    let parts = content_streams(doc, page_dict);
    let mut segs: Vec<Segment> = Vec::new();
    let mut chunks: Vec<Vec<u8>> = Vec::new();
    let mut at = 0usize;
    for (k, p) in parts.iter().enumerate() {
        let bytes = match &p.stream {
            Obj::Stream(s) => decode_stream(s),
            _ => None,
        };
        let Some(bytes) = bytes else {
            reader.problems.push(Problem { at: Some(k), what: "unreadable content stream".into(), where_key: None });
            continue;
        };
        if !chunks.is_empty() {
            chunks.push(vec![10u8]);
            at += 1;
        }
        let raw_stream = match &p.stream {
            Obj::Stream(s) => s.as_ref().clone(),
            _ => Stream { dict: Dict::new(), data: Vec::new() },
        };
        segs.push(Segment { reference: p.reference, s: at, e: at + bytes.len(), raw: raw_stream });
        at += bytes.len();
        chunks.push(bytes);
    }
    let refs: Vec<&[u8]> = chunks.iter().map(|c| c.as_slice()).collect();
    let page_bytes = crate::base_lex::concat(&refs);
    let parsed = parse_ops(&page_bytes, page_bytes.len());
    let page_res = match doc.inherited(page_dict, "Resources") {
        Some(Obj::Dict(d)) => Some(d.clone()),
        _ => None,
    };
    reader.contents.insert(
        "page".into(),
        Content {
            key: "page".into(),
            bytes: page_bytes,
            ops: parsed.ops,
            problems: parsed.problems,
            tail: parsed.tail,
            segments: segs,
            resources: page_res,
            depth: 0,
            uses: 0,
            reference: None,
            raw: None,
        },
    );
    reader.walk("page", I, 0, None, None, None, &[]);
    let mut problems = std::mem::take(&mut reader.problems);
    for c in reader.contents.values() {
        for p in &c.problems {
            problems.push(Problem { at: Some(p.at), what: p.what.clone(), where_key: Some(c.key.clone()) });
        }
    }
    Ok(PageContent {
        index,
        page: page_ref,
        contents: reader.contents,
        objects: reader.objects,
        by_id: reader.by_id,
        by_key: reader.by_key,
        problems,
        fonts: reader.fonts,
    })
}

/// Objects of these kinds, in painting order ("select only text / images / shapes").
pub fn objects_of_kind<'a>(pc: &'a PageContent, kinds: &[&str]) -> Vec<&'a ContentObject> {
    pc.objects
        .iter()
        .filter(|o| {
            let k = match o.kind {
                ObjectKind::Path => "shape",
                ObjectKind::Image => "picture",
                k => k.as_str(),
            };
            kinds.contains(&k)
        })
        .collect()
}

/// Objects whose box meets the page-space rectangle (marquee select).
pub fn objects_in(pc: &PageContent, rect: [f64; 4], touching: bool) -> Vec<&ContentObject> {
    let x0 = rect[0].min(rect[2]);
    let y0 = rect[1].min(rect[3]);
    let x1 = rect[0].max(rect[2]);
    let y1 = rect[1].max(rect[3]);
    pc.objects
        .iter()
        .filter(|o| {
            if !o.bbox[0].is_finite() || o.kind == ObjectKind::Clip || o.kind == ObjectKind::Shading {
                return false;
            }
            let inside = o.bbox[0] >= x0 && o.bbox[1] >= y0 && o.bbox[2] <= x1 && o.bbox[3] <= y1;
            let meets = o.bbox[0] <= x1 && o.bbox[2] >= x0 && o.bbox[1] <= y1 && o.bbox[3] >= y0;
            if touching { meets } else { inside }
        })
        .collect()
}

// ---- canonical JSON (the shape the tests compare with the JS oracle) ----------------------------------
fn num_json(v: f64) -> Value {
    match serde_json::Number::from_f64(v) {
        Some(n) => Value::Number(n),
        None => Value::Null,
    }
}

fn nums_json(v: &[f64]) -> Value {
    Value::Array(v.iter().map(|x| num_json(*x)).collect())
}

/// A token as canonical JSON.
pub fn token_json(t: &Token) -> Value {
    let mut m = Map::new();
    m.insert("t".into(), Value::String(t.kind.type_name().into()));
    m.insert("s".into(), Value::from(t.s));
    m.insert("e".into(), Value::from(t.e));
    let v = match &t.kind {
        Kind::Num(x) => num_json(*x),
        Kind::Name(x) => Value::String(x.clone()),
        Kind::Str(b) | Kind::Hex(b) => Value::Array(b.iter().map(|x| Value::from(*x)).collect()),
        Kind::Bool(x) => Value::Bool(*x),
        Kind::Null => Value::Null,
        Kind::Arr(items) | Kind::Dict(items) => Value::Array(items.iter().map(token_json).collect()),
        Kind::Op(x) | Kind::Kw(x) => Value::String(x.clone()),
        Kind::LBracket | Kind::RBracket | Kind::LDict | Kind::RDict | Kind::LBrace | Kind::RBrace => Value::Null,
    };
    m.insert("v".into(), v);
    if matches!(t.kind, Kind::Str(_)) || t.open {
        m.insert("open".into(), Value::Bool(t.open));
    }
    Value::Object(m)
}

fn op_json(o: &Op) -> Value {
    let mut m = Map::new();
    m.insert("op".into(), Value::String(o.op.clone()));
    m.insert("args".into(), Value::Array(o.args.iter().map(token_json).collect()));
    m.insert("s".into(), Value::from(o.s));
    m.insert("e".into(), Value::from(o.e));
    if !o.dict.is_empty() || o.data.is_some() {
        m.insert("dict".into(), Value::Array(o.dict.iter().map(token_json).collect()));
        if let Some((s, e)) = o.data {
            let mut d = Map::new();
            d.insert("s".into(), Value::from(s));
            d.insert("e".into(), Value::from(e));
            m.insert("data".into(), Value::Object(d));
        }
    }
    Value::Object(m)
}

fn path_seg_json(s: &PathSeg) -> Value {
    match s {
        PathSeg::Move(x, y) => Value::Array(vec![Value::String("M".into()), num_json(*x), num_json(*y)]),
        PathSeg::Line(x, y) => Value::Array(vec![Value::String("L".into()), num_json(*x), num_json(*y)]),
        PathSeg::Curve(a, b, c, d, e, f) => Value::Array(vec![
            Value::String("C".into()),
            num_json(*a),
            num_json(*b),
            num_json(*c),
            num_json(*d),
            num_json(*e),
            num_json(*f),
        ]),
        PathSeg::Close => Value::Array(vec![Value::String("Z".into())]),
    }
}

fn color_state_json(c: &Option<ColorState>) -> Value {
    match c {
        Some(c) => {
            let mut m = Map::new();
            m.insert("op".into(), Value::String(c.op.clone()));
            m.insert("i".into(), Value::from(c.i));
            Value::Object(m)
        }
        None => Value::Null,
    }
}

/// A font's canonical summary.
pub fn font_info_json(f: &FontInfo) -> Value {
    let mut m = Map::new();
    m.insert("base".into(), Value::String(f.base.clone()));
    m.insert("subtype".into(), Value::String(f.subtype.clone()));
    m.insert("subset".into(), Value::Bool(f.subset));
    m.insert("twoByte".into(), Value::Bool(f.two_byte));
    m.insert(
        "problem".into(),
        match &f.problem {
            Some(p) => Value::String(p.clone()),
            None => Value::Null,
        },
    );
    m.insert("resName".into(), Value::String(f.res_name.clone()));
    Value::Object(m)
}

impl ContentObject {
    /// The object as canonical JSON (all fields the kinds carry).
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), Value::from(self.id));
        m.insert("key".into(), Value::String(self.key.clone()));
        m.insert("kind".into(), Value::String(self.kind.as_str().into()));
        m.insert("where".into(), Value::String(self.where_key.clone()));
        m.insert("first".into(), Value::from(self.first));
        m.insert("last".into(), Value::from(self.last));
        m.insert("bbox".into(), nums_json(&self.bbox));
        m.insert("ctm".into(), nums_json(&self.ctm));
        m.insert(
            "parent".into(),
            match self.parent {
                Some(p) => Value::from(p),
                None => Value::Null,
            },
        );
        if let Some(c) = self.clip_box {
            m.insert("clipBox".into(), nums_json(&c));
        }
        match self.kind {
            ObjectKind::Path => {
                m.insert(
                    "paint".into(),
                    match &self.paint {
                        Some(p) => Value::String(p.clone()),
                        None => Value::Null,
                    },
                );
                m.insert(
                    "clip".into(),
                    match &self.clip {
                        Some(p) => Value::String(p.clone()),
                        None => Value::Null,
                    },
                );
                m.insert("d".into(), Value::Array(self.d.iter().map(path_seg_json).collect()));
                m.insert("lw".into(), num_json(self.lw));
                m.insert("userLw".into(), num_json(self.user_lw));
                m.insert("stroke".into(), color_state_json(&self.stroke));
                m.insert("fill".into(), color_state_json(&self.fill));
                m.insert(
                    "strokeRgb".into(),
                    match &self.stroke_rgb {
                        Some(p) => Value::String(p.clone()),
                        None => Value::Null,
                    },
                );
                m.insert(
                    "fillRgb".into(),
                    match &self.fill_rgb {
                        Some(p) => Value::String(p.clone()),
                        None => Value::Null,
                    },
                );
                m.insert("evenOdd".into(), Value::Bool(self.even_odd));
                m.insert("inText".into(), Value::Bool(self.in_text));
            }
            ObjectKind::Clip => {
                m.insert(
                    "clip".into(),
                    match &self.clip {
                        Some(p) => Value::String(p.clone()),
                        None => Value::Null,
                    },
                );
                m.insert("d".into(), Value::Array(self.d.iter().map(path_seg_json).collect()));
            }
            ObjectKind::Text => {
                m.insert(
                    "font".into(),
                    match &self.font {
                        Some(p) => Value::String(p.clone()),
                        None => Value::Null,
                    },
                );
                m.insert("size".into(), num_json(self.size));
                m.insert(
                    "info".into(),
                    match &self.info {
                        Some(f) => font_info_json(f),
                        None => Value::Null,
                    },
                );
                m.insert("text".into(), Value::String(self.text.clone()));
                m.insert("tm".into(), nums_json(&self.tm));
                m.insert("tlm".into(), nums_json(&self.tlm));
                m.insert("startX".into(), num_json(self.start_x));
                m.insert("adv".into(), num_json(self.adv));
                m.insert("tc".into(), num_json(self.tc));
                m.insert("tw".into(), num_json(self.tw));
                m.insert("th".into(), num_json(self.th));
                m.insert(
                    "fillRgb".into(),
                    match &self.fill_rgb {
                        Some(p) => Value::String(p.clone()),
                        None => Value::Null,
                    },
                );
            }
            ObjectKind::Image => {
                m.insert("inline".into(), Value::Bool(self.inline));
                m.insert(
                    "name".into(),
                    match &self.name {
                        Some(p) => Value::String(p.clone()),
                        None => Value::Null,
                    },
                );
                m.insert(
                    "ref".into(),
                    match self.reference {
                        Some((n, g)) => Value::Array(vec![Value::from(n), Value::from(g)]),
                        None => Value::Null,
                    },
                );
            }
            ObjectKind::Form => {
                m.insert(
                    "name".into(),
                    match &self.name {
                        Some(p) => Value::String(p.clone()),
                        None => Value::Null,
                    },
                );
                m.insert(
                    "ref".into(),
                    match self.reference {
                        Some((n, g)) => Value::Array(vec![Value::from(n), Value::from(g)]),
                        None => Value::Null,
                    },
                );
                m.insert(
                    "form".into(),
                    match &self.form {
                        Some(p) => Value::String(p.clone()),
                        None => Value::Null,
                    },
                );
            }
            ObjectKind::Shading => {}
        }
        Value::Object(m)
    }
}

impl Content {
    fn to_json(&self, has_segments: bool) -> Value {
        let mut m = Map::new();
        m.insert("key".into(), Value::String(self.key.clone()));
        let mut hex = String::with_capacity(self.bytes.len() * 2);
        for b in &self.bytes {
            hex.push_str(&format!("{b:02x}"));
        }
        m.insert("bytes".into(), Value::String(hex));
        m.insert("ops".into(), Value::Array(self.ops.iter().map(op_json).collect()));
        m.insert(
            "problems".into(),
            Value::Array(
                self.problems
                    .iter()
                    .map(|p| {
                        let mut pm = Map::new();
                        pm.insert("at".into(), Value::from(p.at));
                        pm.insert("what".into(), Value::String(p.what.clone()));
                        Value::Object(pm)
                    })
                    .collect(),
            ),
        );
        m.insert("depth".into(), Value::from(self.depth));
        if has_segments {
            m.insert(
                "segments".into(),
                Value::Array(
                    self.segments
                        .iter()
                        .map(|s| {
                            let mut sm = Map::new();
                            sm.insert(
                                "ref".into(),
                                match s.reference {
                                    Some((n, g)) => Value::Array(vec![Value::from(n), Value::from(g)]),
                                    None => Value::Null,
                                },
                            );
                            sm.insert("s".into(), Value::from(s.s));
                            sm.insert("e".into(), Value::from(s.e));
                            Value::Object(sm)
                        })
                        .collect(),
                ),
            );
        } else {
            m.insert("uses".into(), Value::from(self.uses));
            m.insert(
                "ref".into(),
                match self.reference {
                    Some((n, g)) => Value::Array(vec![Value::from(n), Value::from(g)]),
                    None => Value::Null,
                },
            );
        }
        Value::Object(m)
    }
}

impl PageContent {
    /// The page content as canonical JSON (the shape the JS oracle script emits for parity tests).
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("index".into(), Value::from(self.index));
        m.insert("page".into(), Value::Array(vec![Value::from(self.page.0), Value::from(self.page.1)]));
        let mut contents = Map::new();
        for (k, c) in &self.contents {
            contents.insert(k.clone(), c.to_json(k == "page"));
        }
        m.insert("contents".into(), Value::Object(contents));
        m.insert("objects".into(), Value::Array(self.objects.iter().map(ContentObject::to_json).collect()));
        m.insert("byId".into(), Value::Array(self.objects.iter().map(|o| Value::from(o.id)).collect()));
        let mut by_key = Map::new();
        for (k, idx) in &self.by_key {
            if let Some(o) = self.objects.get(*idx) {
                by_key.insert(k.clone(), Value::from(o.id));
            }
        }
        m.insert("byKey".into(), Value::Object(by_key));
        m.insert(
            "problems".into(),
            Value::Array(
                self.problems
                    .iter()
                    .map(|p| {
                        let mut pm = Map::new();
                        if let Some(a) = p.at {
                            pm.insert("at".into(), Value::from(a));
                        }
                        pm.insert("what".into(), Value::String(p.what.clone()));
                        if let Some(w) = &p.where_key {
                            pm.insert("where".into(), Value::String(w.clone()));
                        }
                        Value::Object(pm)
                    })
                    .collect(),
            ),
        );
        let mut fonts = Map::new();
        for (k, f) in &self.fonts {
            fonts.insert(
                k.clone(),
                match f {
                    Some(f) => font_info_json(f),
                    None => Value::Null,
                },
            );
        }
        m.insert("fonts".into(), Value::Object(fonts));
        Value::Object(m)
    }
}
