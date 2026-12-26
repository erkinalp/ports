//! `base-edit.js` of 0.16.0 (MRK-005): edits to a page's own content as data, and the working copy they make.
//!
//! A sheet's edits are one plain object (`BaseState`), kept in the Store (so they undo with the markups, and in
//! autosave): `o` keyed by `base-content` object keys (objects in the ORIGINAL content), holding a page-space matrix
//! `T`, moved path points `nodes` (op index → user-space numbers), `stroke`/`fill` (`#rrggbb`), `lw` page units,
//! `del`, `text` new words and `img` a replacement picture; `add` paths drawn into the page (page-space M/L/C/Z) and
//! pasted page content (`kind: "pdf"`, base64 one-page PDF, copied `box`, page-space `T`), written as a form XObject.
//!
//! Ported: `emptyBase`/`isEmptyBase` ([`empty_base`], [`is_empty_base`]), `cleanBase`/`cleanPasted` (untrusted
//! state and autosave data), `withMove`/`withPatch`/`withDelete`/`withAdded`/`withNodes`/`withPicture` (every one
//! returns a new state), `pastedD`, `addedBytes`, `pageEdits`, `buildWorking` (original bytes + every sheet's edits:
//! replacement pictures embedded and named in the resources of the content that draws the old one, the Helvetica
//! fallback named in the fonts of a text run whose font lacks letters, `applyEdits`, pasted pages embedded once per
//! file as form XObjects and appended with the added paths), `objectGeom`/`flattenD`/`hitTest`/`inRect`/`boxOf`/
//! `outline`/`shown`/`nodesOf`/`moveNode` on the EDITED geometry, `contentFromList` and the base64 helpers.
//! Spec gaps: a replacement picture or pasted page whose bytes this crate's PNG decoder / stream decoder cannot
//! read is refused (`picture` / `paste`) where pdf-lib would throw or decode it (LZW, ASCIIHex, ASCII85,
//! RunLength; interlaced PNGs); the pasted page copy caps recursion depth and object count (hostile input);
//! a page's shared `/Resources` dictionary is copied rather than shared when it is inherited as a direct dictionary.

use crate::base_content::{
    ContentObject, Edit, I, Matrix, ObjEdit, ObjectKind, PageContent, PathSeg, ResSlot, append_content, apply, apply_edits,
    content_streams, edit_blocker, inv, mul, object_edits, read_page, read_res, resource_slot, write_res,
};
use crate::base_lex::{ascii, num};
use crate::libdoc::{LibDoc, Ref, decode_stream, deflate};
use crate::obj::{Dict, Obj, Stream};
use cc_markup::content_clip::{clip_str, norm_rotate};
use cc_markup::imagestamp::{b64_decode, b64_encode, clean_image, image_info};
use cc_markup::js::{ns, slice16};
use cc_markup::shapes::{Item, Seg};
use indexmap::IndexMap;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Limits on untrusted state (`LIMITS` of `base-edit.js`).
pub const LIMITS_OBJECTS: usize = 20_000;
pub const LIMITS_ADDED: usize = 2_000;
pub const LIMITS_COMMANDS: usize = 20_000;
pub const LIMITS_TEXT: usize = 2_000;
pub const LIMITS_PASTED: usize = 200;
pub const LIMITS_PDF_CHARS: usize = 8_000_000;

/// `limits` as one struct (the JS `LIMITS`).
pub const LIMITS: Limits = Limits {
    objects: LIMITS_OBJECTS,
    added: LIMITS_ADDED,
    commands: LIMITS_COMMANDS,
    text: LIMITS_TEXT,
    pasted: LIMITS_PASTED,
    pdf_chars: LIMITS_PDF_CHARS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub objects: usize,
    pub added: usize,
    pub commands: usize,
    pub text: usize,
    pub pasted: usize,
    pub pdf_chars: usize,
}

/// One object's edits (`o[key]`). `t`/`nodes`/`stroke`/`fill`/`lw`/`del`/`text`/`img` are the persisted data;
/// `img_name`, `img_w`, `img_h`, `fb_name` are set on the working copy `buildWorking` uses (`imgName`, `imgW`,
/// `imgH`, `fbName` in the JS), never read from or written to a cleaned state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BaseEdit {
    pub t: Option<Matrix>,
    pub nodes: Option<BTreeMap<usize, Vec<f64>>>,
    pub stroke: Option<String>,
    pub fill: Option<String>,
    pub lw: Option<f64>,
    pub del: bool,
    pub text: Option<String>,
    pub img: Option<String>,
    pub(crate) img_name: Option<String>,
    pub(crate) img_w: Option<f64>,
    pub(crate) img_h: Option<f64>,
    pub(crate) fb_name: Option<String>,
}

impl BaseEdit {
    /// No persisted property set (`Object.keys(e).length === 0`).
    pub fn is_empty_edit(&self) -> bool {
        self.t.is_none()
            && self.nodes.is_none()
            && self.stroke.is_none()
            && self.fill.is_none()
            && self.lw.is_none()
            && !self.del
            && self.text.is_none()
            && self.img.is_none()
    }

    /// The persisted JSON shape (`{T, nodes, stroke, fill, lw, del, text, img}`, only the set ones).
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        if let Some(t) = &self.t {
            m.insert("T".into(), nums_json(t));
        }
        if let Some(nodes) = &self.nodes {
            let mut nm = Map::new();
            for (i, v) in nodes {
                nm.insert(i.to_string(), nums_json(v));
            }
            m.insert("nodes".into(), Value::Object(nm));
        }
        if let Some(s) = &self.stroke {
            m.insert("stroke".into(), Value::String(s.clone()));
        }
        if let Some(s) = &self.fill {
            m.insert("fill".into(), Value::String(s.clone()));
        }
        if let Some(x) = self.lw {
            m.insert("lw".into(), num_json(x));
        }
        if self.del {
            m.insert("del".into(), Value::Bool(true));
        }
        if let Some(s) = &self.text {
            m.insert("text".into(), Value::String(s.clone()));
        }
        if let Some(s) = &self.img {
            m.insert("img".into(), Value::String(s.clone()));
        }
        Value::Object(m)
    }
}

/// A path drawn into the page (`add` item without `kind: "pdf"`). `lw` absent means the default (1) for drawing,
/// while `cleanBase` always stores it.
#[derive(Debug, Clone, PartialEq)]
pub struct AddedPath {
    pub id: String,
    pub d: Vec<PathSeg>,
    pub stroke: Option<String>,
    pub fill: Option<String>,
    pub lw: Option<f64>,
    pub cap: Option<String>,
    pub join: Option<String>,
    pub dash: Option<Vec<f64>>,
    pub even_odd: bool,
}

/// Pasted page content (`add` item with `kind: "pdf"`): a one-page PDF holding only what was copied, the copied
/// part in that page's space (`box`), and the matrix from that page's space to this page's (`t`).
#[derive(Debug, Clone, PartialEq)]
pub struct AddedPdf {
    pub id: String,
    pub pdf: String,
    pub box_: [f64; 4],
    pub t: Matrix,
    /// set only by `withPatch` on a pasted item (the JS keeps them on the object; nothing reads them)
    pub stroke: Option<String>,
    pub fill: Option<String>,
    pub lw: Option<f64>,
}

/// One `add` item.
#[derive(Debug, Clone, PartialEq)]
pub enum Added {
    Path(AddedPath),
    Pdf(AddedPdf),
}

impl Added {
    pub fn id(&self) -> &str {
        match self {
            Added::Path(p) => &p.id,
            Added::Pdf(p) => &p.id,
        }
    }
    /// The JS `kind` (a path item has no `kind` property and is drawn as a path).
    pub fn kind(&self) -> &'static str {
        match self {
            Added::Path(_) => "path",
            Added::Pdf(_) => "pdf",
        }
    }
    pub fn to_json(&self) -> Value {
        match self {
            Added::Path(p) => {
                let mut m = Map::new();
                m.insert("id".into(), Value::String(p.id.clone()));
                m.insert("d".into(), Value::Array(p.d.iter().map(path_seg_json).collect()));
                if let Some(s) = &p.stroke {
                    m.insert("stroke".into(), Value::String(s.clone()));
                }
                if let Some(s) = &p.fill {
                    m.insert("fill".into(), Value::String(s.clone()));
                }
                if let Some(x) = p.lw {
                    m.insert("lw".into(), num_json(x));
                }
                if let Some(s) = &p.cap {
                    m.insert("cap".into(), Value::String(s.clone()));
                }
                if let Some(s) = &p.join {
                    m.insert("join".into(), Value::String(s.clone()));
                }
                if let Some(v) = &p.dash {
                    m.insert("dash".into(), nums_json(v));
                }
                if p.even_odd {
                    m.insert("evenOdd".into(), Value::Bool(true));
                }
                Value::Object(m)
            }
            Added::Pdf(p) => {
                let mut m = Map::new();
                m.insert("id".into(), Value::String(p.id.clone()));
                m.insert("kind".into(), Value::String("pdf".into()));
                m.insert("pdf".into(), Value::String(p.pdf.clone()));
                m.insert("box".into(), nums_json(&p.box_));
                m.insert("T".into(), nums_json(&p.t));
                if let Some(s) = &p.stroke {
                    m.insert("stroke".into(), Value::String(s.clone()));
                }
                if let Some(s) = &p.fill {
                    m.insert("fill".into(), Value::String(s.clone()));
                }
                if let Some(x) = p.lw {
                    m.insert("lw".into(), num_json(x));
                }
                Value::Object(m)
            }
        }
    }
}

/// One sheet's edits (`{o, add}`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BaseState {
    pub o: IndexMap<String, BaseEdit>,
    pub add: Vec<Added>,
}

impl BaseState {
    pub fn to_json(&self) -> Value {
        let mut o = Map::new();
        for (k, e) in &self.o {
            o.insert(k.clone(), e.to_json());
        }
        let mut m = Map::new();
        m.insert("o".into(), Value::Object(o));
        m.insert("add".into(), Value::Array(self.add.iter().map(Added::to_json).collect()));
        Value::Object(m)
    }
}

fn num_json(v: f64) -> Value {
    match serde_json::Number::from_f64(v) {
        Some(n) => Value::Number(n),
        None => Value::Null,
    }
}

fn nums_json(v: &[f64]) -> Value {
    Value::Array(v.iter().map(|x| num_json(*x)).collect())
}

/// A path command as the JS data shape (`["M",x,y]`, `["C",x1,y1,x2,y2,x3,y3]`, `["Z"]`).
pub fn path_seg_json(c: &PathSeg) -> Value {
    match c {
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

/// `emptyBase()`.
pub fn empty_base() -> BaseState {
    BaseState::default()
}

/// `isEmptyBase(st)`: no edits at all (`st` absent counts as empty).
pub fn is_empty_base(st: Option<&BaseState>) -> bool {
    st.is_none_or(|s| s.o.is_empty() && s.add.is_empty())
}

fn finite_val(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && x.abs() < 1e7)
}

fn matrix_of(v: Option<&Value>) -> Option<Matrix> {
    let a = v?.as_array()?;
    if a.len() != 6 {
        return None;
    }
    let vals: Option<Vec<f64>> = a.iter().map(|x| finite_val(Some(x))).collect();
    let vals = vals?;
    let mut m = [0.0; 6];
    for (i, x) in vals.iter().enumerate() {
        m[i] = *x;
    }
    Some(m)
}

fn is_hex_lower(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_key(s: &str) -> bool {
    if s.is_empty() || s.len() > 7 + 12 * 8 {
        return false;
    }
    let parts: Vec<&str> = s.split('/').collect();
    if parts.len() > 13 {
        return false;
    }
    parts.iter().all(|p| !p.is_empty() && p.len() <= 7 && p.bytes().all(|b| b.is_ascii_digit()))
}

fn is_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn entries_of(v: &Value) -> Vec<(String, &Value)> {
    match v {
        Value::Object(m) => m.iter().map(|(k, x)| (k.clone(), x)).collect(),
        Value::Array(a) => a.iter().enumerate().map(|(i, x)| (i.to_string(), x)).collect(),
        _ => Vec::new(),
    }
}

fn parse_nodes(v: &Value) -> BTreeMap<usize, Vec<f64>> {
    let mut nodes = BTreeMap::new();
    if !(v.is_object() || v.is_array()) {
        return nodes;
    }
    for (i, nums) in entries_of(v) {
        if !(1..=7).contains(&i.len()) || !i.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Some(arr) = nums.as_array() else { continue };
        if arr.len() > 6 {
            continue;
        }
        let vals: Option<Vec<f64>> = arr.iter().map(|x| finite_val(Some(x))).collect();
        if let Some(vals) = vals {
            if let Ok(idx) = i.parse::<usize>() {
                nodes.insert(idx, vals);
            }
        }
    }
    nodes
}

fn strip_controls(s: &str) -> String {
    s.chars()
        .filter(|c| {
            let u = u32::from(*c);
            !(u <= 8 || (0x0b..=0x1f).contains(&u) || u == 0x7f)
        })
        .collect()
}

fn b64_ok(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let b = s.as_bytes();
    let mut end = b.len();
    let mut pad = 0usize;
    while end > 0 && b[end - 1] == b'=' && pad < 2 {
        end -= 1;
        pad += 1;
    }
    if end == 0 {
        return false;
    }
    b[..end].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'+' || *c == b'/')
}

/// `cleanBase(raw)`: one sheet's edits from a file or autosave (untrusted); anything that does not fit is left out.
pub fn clean_base(raw: &Value) -> BaseState {
    let mut out = BaseState::default();
    let Some(ro) = raw.as_object() else {
        return out;
    };
    let mut n = 0usize;
    if let Some(o_val) = ro.get("o") {
        if o_val.is_object() || o_val.is_array() {
            for (k, v) in entries_of(o_val) {
                let obj_like = v.is_object() || v.is_array();
                if !is_key(&k) || !obj_like {
                    continue;
                }
                n += 1;
                if n > LIMITS_OBJECTS {
                    continue;
                }
                let mut e = BaseEdit::default();
                if let Some(t) = matrix_of(v.get("T")) {
                    if (t[0] * t[3] - t[1] * t[2]).abs() > 1e-9 {
                        e.t = Some(t);
                    }
                }
                if let Some(nv) = v.get("nodes") {
                    if nv.is_object() || nv.is_array() {
                        let nodes = parse_nodes(nv);
                        if !nodes.is_empty() {
                            e.nodes = Some(nodes);
                        }
                    }
                }
                if let Some(s) = v.get("stroke").and_then(Value::as_str) {
                    if is_hex_lower(s) {
                        e.stroke = Some(s.to_string());
                    }
                }
                if let Some(s) = v.get("fill").and_then(Value::as_str) {
                    if is_hex_lower(s) {
                        e.fill = Some(s.to_string());
                    }
                }
                if let Some(x) = finite_val(v.get("lw")) {
                    if (0.0..=1000.0).contains(&x) {
                        e.lw = Some(x);
                    }
                }
                if v.get("del").and_then(Value::as_bool) == Some(true) {
                    e.del = true;
                }
                if let Some(s) = v.get("text").and_then(Value::as_str) {
                    e.text = Some(slice16(&strip_controls(s), LIMITS_TEXT));
                }
                if let Some(s) = v.get("img").and_then(Value::as_str) {
                    if !clean_image(s).is_empty() {
                        e.img = Some(s.to_string());
                    }
                }
                if !e.is_empty_edit() {
                    out.o.insert(k, e);
                }
            }
        }
    }
    let mut cmds = 0usize;
    let mut pasted = 0usize;
    if let Some(add_val) = ro.get("add") {
        if let Some(arr) = add_val.as_array() {
            for a in arr {
                if out.add.len() >= LIMITS_ADDED || !(a.is_object() || a.is_array()) {
                    continue;
                }
                if a.get("kind").and_then(Value::as_str) == Some("pdf") {
                    pasted += 1;
                    if pasted <= LIMITS_PASTED {
                        if let Some(p) = clean_pasted(a, out.add.len()) {
                            out.add.push(Added::Pdf(p));
                        }
                    }
                    continue;
                }
                let Some(d_arr) = a.get("d").and_then(Value::as_array) else {
                    continue;
                };
                let mut d: Vec<PathSeg> = Vec::new();
                let mut ok = true;
                for c in d_arr {
                    let Some(ca) = c.as_array() else {
                        ok = false;
                        break;
                    };
                    cmds += 1;
                    if cmds > LIMITS_COMMANDS {
                        ok = false;
                        break;
                    }
                    let op = ca.first().and_then(Value::as_str);
                    let want = match op {
                        Some("M") | Some("L") => 2usize,
                        Some("C") => 6,
                        Some("Z") => 0,
                        _ => {
                            ok = false;
                            break;
                        }
                    };
                    if ca.len() != want + 1 {
                        ok = false;
                        break;
                    }
                    let mut vals: Vec<f64> = Vec::with_capacity(want);
                    let mut all = true;
                    for x in ca.iter().skip(1) {
                        match finite_val(Some(x)) {
                            Some(v) => vals.push(v),
                            None => {
                                all = false;
                                break;
                            }
                        }
                    }
                    if !all {
                        ok = false;
                        break;
                    }
                    let seg = match op {
                        Some("M") => PathSeg::Move(vals[0], vals[1]),
                        Some("L") => PathSeg::Line(vals[0], vals[1]),
                        Some("C") => PathSeg::Curve(vals[0], vals[1], vals[2], vals[3], vals[4], vals[5]),
                        Some("Z") => PathSeg::Close,
                        _ => {
                            ok = false;
                            break;
                        }
                    };
                    d.push(seg);
                }
                if !ok || d.is_empty() || !matches!(d.first(), Some(PathSeg::Move(..))) {
                    continue;
                }
                let id = a
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|s| is_id(s))
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("a{}", out.add.len()));
                let mut p = AddedPath { id, d, stroke: None, fill: None, lw: None, cap: None, join: None, dash: None, even_odd: false };
                if let Some(s) = a.get("stroke").and_then(Value::as_str) {
                    if is_hex_lower(s) {
                        p.stroke = Some(s.to_string());
                    }
                }
                if let Some(s) = a.get("fill").and_then(Value::as_str) {
                    if is_hex_lower(s) {
                        p.fill = Some(s.to_string());
                    }
                }
                if p.stroke.is_none() && p.fill.is_none() {
                    continue;
                }
                p.lw = Some(finite_val(a.get("lw")).filter(|x| (0.0..=1000.0).contains(x)).unwrap_or(1.0));
                if let Some(s) = a.get("cap").and_then(Value::as_str) {
                    if s == "round" || s == "square" {
                        p.cap = Some(s.to_string());
                    }
                }
                if let Some(s) = a.get("join").and_then(Value::as_str) {
                    if s == "round" || s == "bevel" {
                        p.join = Some(s.to_string());
                    }
                }
                if let Some(dash) = a.get("dash").and_then(Value::as_array) {
                    if dash.len() <= 8 {
                        let vals: Option<Vec<f64>> = dash.iter().map(|x| finite_val(Some(x)).filter(|v| *v >= 0.0)).collect();
                        if let Some(vals) = vals {
                            p.dash = Some(vals);
                        }
                    }
                }
                if a.get("evenOdd").and_then(Value::as_bool) == Some(true) {
                    p.even_odd = true;
                }
                out.add.push(Added::Path(p));
            }
        }
    }
    out
}

/// `cleanPasted(a, n)`: pasted page content (untrusted): a one-page PDF as base64 (`%PDF-` first), a finite box,
/// a matrix that keeps its area.
pub fn clean_pasted(a: &Value, n: usize) -> Option<AddedPdf> {
    let obj = a.as_object()?;
    if obj.get("kind").and_then(Value::as_str) != Some("pdf") {
        return None;
    }
    let pdf = obj.get("pdf").and_then(Value::as_str)?;
    if pdf.chars().count() > LIMITS_PDF_CHARS || !pdf.starts_with("JVBERi0") || !b64_ok(pdf) {
        return None;
    }
    let t = matrix_of(obj.get("T"))?;
    if (t[0] * t[3] - t[1] * t[2]).abs() < 1e-6 {
        return None;
    }
    let box_v = obj.get("box")?.as_array()?;
    if box_v.len() != 4 {
        return None;
    }
    let vals: Option<Vec<f64>> = box_v.iter().map(|x| finite_val(Some(x))).collect();
    let v = vals?;
    if v[2] <= v[0] || v[3] <= v[1] {
        return None;
    }
    let id = obj.get("id").and_then(Value::as_str).filter(|s| is_id(s)).map(str::to_string).unwrap_or_else(|| format!("p{n}"));
    Some(AddedPdf { id, pdf: pdf.to_string(), box_: [v[0], v[1], v[2], v[3]], t, stroke: None, fill: None, lw: None })
}

/// `pastedD(a)`: a pasted item's outline on its page (the copied box carried by `T`).
pub fn pasted_d(a: &AddedPdf) -> Vec<PathSeg> {
    let [x0, y0, x1, y1] = a.box_;
    let p = |x: f64, y: f64| apply(&a.t, x, y);
    let (p0, p1, p2, p3) = (p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1));
    vec![PathSeg::Move(p0[0], p0[1]), PathSeg::Line(p1[0], p1[1]), PathSeg::Line(p2[0], p2[1]), PathSeg::Line(p3[0], p3[1]), PathSeg::Close]
}

// ---- the next state (every function returns a new object) ------------------------------------------

/// `withMove(st, keys, T)`: move / scale selected objects by a page-space matrix (after whatever they had).
pub fn with_move(st: Option<&BaseState>, keys: &[String], t: &Matrix) -> BaseState {
    let mut next = st.cloned().unwrap_or_default();
    for k in keys {
        if let Some(id) = k.strip_prefix("a:") {
            if let Some(item) = next.add.iter_mut().find(|x| x.id() == id) {
                match item {
                    Added::Pdf(p) => p.t = mul(&p.t, t),
                    Added::Path(p) => p.d = p.d.iter().map(|c| map_cmd(c, t)).collect(),
                }
            }
            continue;
        }
        let e = next.o.entry(k.clone()).or_default();
        let m = e.t.unwrap_or(I);
        e.t = Some(mul(&m, t));
    }
    next
}

/// `withPatch(st, keys, patch)`: set colour / width / words / matrix / nodes on selected objects (a `null` field
/// clears it; an added path only takes `stroke`, `fill` and `lw`; an edit left with no fields is dropped).
pub fn with_patch(st: Option<&BaseState>, keys: &[String], patch: &Value) -> BaseState {
    let mut next = st.cloned().unwrap_or_default();
    let entries: Vec<(String, Value)> = match patch {
        Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        _ => Vec::new(),
    };
    for k in keys {
        if let Some(id) = k.strip_prefix("a:") {
            if let Some(item) = next.add.iter_mut().find(|x| x.id() == id) {
                for f in ["stroke", "fill", "lw"] {
                    if let Some((_, v)) = entries.iter().find(|(name, _)| name == f) {
                        match (&mut *item, f) {
                            (Added::Path(p), "stroke") => p.stroke = if v.is_null() { None } else { v.as_str().map(str::to_string) },
                            (Added::Path(p), "fill") => p.fill = if v.is_null() { None } else { v.as_str().map(str::to_string) },
                            (Added::Path(p), "lw") => p.lw = if v.is_null() { None } else { finite_val(Some(v)) },
                            (Added::Pdf(p), "stroke") => p.stroke = if v.is_null() { None } else { v.as_str().map(str::to_string) },
                            (Added::Pdf(p), "fill") => p.fill = if v.is_null() { None } else { v.as_str().map(str::to_string) },
                            (Added::Pdf(p), "lw") => p.lw = if v.is_null() { None } else { finite_val(Some(v)) },
                            _ => {}
                        }
                    }
                }
            }
            continue;
        }
        let e = next.o.entry(k.clone()).or_default();
        for (f, v) in &entries {
            if v.is_null() {
                match f.as_str() {
                    "T" => e.t = None,
                    "nodes" => e.nodes = None,
                    "stroke" => e.stroke = None,
                    "fill" => e.fill = None,
                    "lw" => e.lw = None,
                    "del" => e.del = false,
                    "text" => e.text = None,
                    "img" => e.img = None,
                    _ => {}
                }
            } else {
                match f.as_str() {
                    "T" => e.t = matrix_of(Some(v)),
                    "nodes" => {
                        let n = parse_nodes(v);
                        e.nodes = if n.is_empty() { None } else { Some(n) };
                    }
                    "stroke" => e.stroke = v.as_str().map(str::to_string),
                    "fill" => e.fill = v.as_str().map(str::to_string),
                    "lw" => e.lw = finite_val(Some(v)),
                    "del" => e.del = v.as_bool() == Some(true),
                    "text" => e.text = v.as_str().map(str::to_string),
                    "img" => e.img = v.as_str().map(str::to_string),
                    _ => {}
                }
            }
        }
        if e.is_empty_edit() {
            next.o.shift_remove(k);
        }
    }
    next
}

/// `withPicture(st, key, src)`: a picture replaced by another (a checked PNG/JPEG data URL).
pub fn with_picture(st: Option<&BaseState>, key: &str, src: &str) -> BaseState {
    if clean_image(src).is_empty() {
        return st.cloned().unwrap_or_default();
    }
    with_patch(st, &[key.to_string()], &serde_json::json!({ "img": src }))
}

/// `withDelete(st, keys)`: remove added items, mark base objects deleted.
pub fn with_delete(st: Option<&BaseState>, keys: &[String]) -> BaseState {
    let mut next = st.cloned().unwrap_or_default();
    for k in keys {
        if let Some(id) = k.strip_prefix("a:") {
            next.add.retain(|x| x.id() != id);
            continue;
        }
        let e = next.o.entry(k.clone()).or_default();
        e.del = true;
    }
    next
}

/// `withAdded(st, items)`: items appended to the page's list.
pub fn with_added(st: Option<&BaseState>, items: &[Added]) -> BaseState {
    let mut next = st.cloned().unwrap_or_default();
    for it in items {
        next.add.push(it.clone());
    }
    next
}

/// `withNodes(st, key, nodes)`: a path's points edited (point editing): the whole override list for that object.
pub fn with_nodes(st: Option<&BaseState>, key: &str, nodes: &BTreeMap<usize, Vec<f64>>) -> BaseState {
    let mut next = st.cloned().unwrap_or_default();
    if key.starts_with("a:") {
        return next;
    }
    let e = next.o.entry(key.to_string()).or_default();
    e.nodes = Some(nodes.clone());
    next
}

/// `fromB64(b64)`.
pub fn from_b64(b64: &str) -> Vec<u8> {
    b64_decode(b64)
}

/// `toB64(bytes)`.
pub fn to_b64(bytes: &[u8]) -> String {
    b64_encode(bytes)
}

fn map_cmd(c: &PathSeg, t: &Matrix) -> PathSeg {
    match c {
        PathSeg::Move(x, y) => {
            let p = apply(t, *x, *y);
            PathSeg::Move(p[0], p[1])
        }
        PathSeg::Line(x, y) => {
            let p = apply(t, *x, *y);
            PathSeg::Line(p[0], p[1])
        }
        PathSeg::Curve(a, b, c, d, e, f) => {
            let p = apply(t, *a, *b);
            let q = apply(t, *c, *d);
            let r = apply(t, *e, *f);
            PathSeg::Curve(p[0], p[1], q[0], q[1], r[0], r[1])
        }
        PathSeg::Close => PathSeg::Close,
    }
}

// ---- writing ---------------------------------------------------------------------------------------

fn rgb(hex: &str) -> String {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    let vals = [f64::from((v >> 16) & 255) / 255.0, f64::from((v >> 8) & 255) / 255.0, f64::from(v & 255) / 255.0];
    vals.iter().map(|x| num(*x)).collect::<Vec<_>>().join(" ")
}

/// Paths drawn into the page → content stream bytes (each in its own `q … Q`, page space). Pasted content draws its
/// form XObject by the name in `names` (id → name; one without a name is left out).
pub fn added_bytes(list: &[Added], names: &HashMap<String, String>) -> Vec<u8> {
    let mut parts: Vec<String> = Vec::new();
    for a in list {
        match a {
            Added::Pdf(p) => {
                if let Some(name) = names.get(&p.id) {
                    parts.push(format!("q {} cm /{} Do Q", p.t.iter().map(|x| num(*x)).collect::<Vec<_>>().join(" "), name));
                }
            }
            Added::Path(p) => {
                let mut out: Vec<String> = vec!["q".into()];
                let has_stroke = p.stroke.as_deref().is_some_and(|s| !s.is_empty());
                let has_fill = p.fill.as_deref().is_some_and(|s| !s.is_empty());
                if has_stroke {
                    out.push(format!("{} RG", rgb(p.stroke.as_deref().unwrap_or(""))));
                }
                if has_fill {
                    out.push(format!("{} rg", rgb(p.fill.as_deref().unwrap_or(""))));
                }
                out.push(format!("{} w", num(p.lw.unwrap_or(1.0))));
                if let Some(cap) = &p.cap {
                    out.push(format!("{} J", if cap == "round" { 1 } else { 2 }));
                }
                if let Some(join) = &p.join {
                    out.push(format!("{} j", if join == "round" { 1 } else { 2 }));
                }
                if let Some(dash) = &p.dash {
                    out.push(format!("[{}] 0 d", dash.iter().map(|x| num(*x)).collect::<Vec<_>>().join(" ")));
                }
                for c in &p.d {
                    match c {
                        PathSeg::Move(x, y) => out.push(format!("{} {} m", num(*x), num(*y))),
                        PathSeg::Line(x, y) => out.push(format!("{} {} l", num(*x), num(*y))),
                        PathSeg::Curve(a, b, c, d, e, f) => {
                            out.push(format!("{} {} {} {} {} {} c", num(*a), num(*b), num(*c), num(*d), num(*e), num(*f)))
                        }
                        PathSeg::Close => out.push("h".into()),
                    }
                }
                let paint = if has_fill && has_stroke {
                    if p.even_odd { "B*" } else { "B" }
                } else if has_fill {
                    if p.even_odd { "f*" } else { "f" }
                } else {
                    "S"
                };
                out.push(paint.into());
                out.push("Q".into());
                parts.push(out.join(" "));
            }
        }
    }
    let mut s = parts.join("\n");
    s.push('\n');
    ascii(&s)
}

/// A refused object edit (`{key, why}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRefusal {
    pub key: String,
    pub why: String,
}

/// A text edit whose font lacks letters (`{key, chars}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageMissing {
    pub key: String,
    pub chars: Vec<char>,
}

/// One sheet's edits → byte edits on its content (`pageEdits`). `{edits, refused: [{key, why}], missing: [{key, chars}]}`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageEdits {
    pub edits: Vec<Edit>,
    pub refused: Vec<PageRefusal>,
    pub missing: Vec<PageMissing>,
}

fn to_obj_edit(e: &BaseEdit) -> ObjEdit {
    ObjEdit {
        t: e.t,
        nodes: e.nodes.as_ref().map(|m| m.iter().map(|(k, v)| (*k, v.clone())).collect()).unwrap_or_default(),
        stroke: e.stroke.clone(),
        fill: e.fill.clone(),
        lw: e.lw,
        del: e.del,
        text: e.text.clone(),
        fb_name: e.fb_name.clone(),
        img_name: e.img_name.clone(),
        img_w: e.img_w,
        img_h: e.img_h,
    }
}

/// `pageEdits(pc, st)`.
pub fn page_edits(pc: &PageContent, st: &BaseState) -> PageEdits {
    let mut out = PageEdits::default();
    for (key, e) in &st.o {
        let Some(&idx) = pc.by_key.get(key) else {
            out.refused.push(PageRefusal { key: key.clone(), why: "gone".into() });
            continue;
        };
        let Some(obj) = pc.objects.get(idx) else {
            out.refused.push(PageRefusal { key: key.clone(), why: "gone".into() });
            continue;
        };
        let r = object_edits(pc, obj, &to_obj_edit(e));
        if let Some(why) = r.refused {
            out.refused.push(PageRefusal { key: key.clone(), why });
            continue;
        }
        if !r.missing.is_empty() {
            out.missing.push(PageMissing { key: key.clone(), chars: r.missing.clone() });
        }
        out.edits.extend(r.edits);
    }
    out
}

/// A refusal while building the working copy (`{page, key, why}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildRefusal {
    pub page: usize,
    pub key: String,
    pub why: String,
}

/// A missing-letter report while building the working copy (`{page, key, chars}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildMissing {
    pub page: usize,
    pub key: String,
    pub chars: Vec<char>,
}

/// Why the working copy could not be built at all: a file we never change (`encrypted` / `signed`) or bytes that do
/// not load (`unreadable`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildError {
    Blocked(&'static str),
    Parse(String),
}

impl BuildError {
    pub fn code(&self) -> &str {
        match self {
            BuildError::Blocked(s) => s,
            BuildError::Parse(_) => "unreadable",
        }
    }
}

/// The working copy `buildWorking` returns.
#[derive(Debug, Clone)]
pub struct Working {
    pub bytes: Vec<u8>,
    pub doc: LibDoc,
    pub refused: Vec<BuildRefusal>,
    pub missing: Vec<BuildMissing>,
    pub pages: usize,
}

fn flate_obj(data: &[u8]) -> Obj {
    let z = deflate(data);
    let mut d = Dict::new();
    d.set("Filter", Obj::Name("FlateDecode".into()));
    d.set("Length", Obj::Num(z.len() as f64));
    Obj::Stream(Box::new(Stream { dict: d, data: z }))
}

struct PushPop {
    push: Option<Ref>,
    pop: Option<Ref>,
}

fn push_pop(doc: &mut LibDoc, pp: &mut PushPop) -> (Ref, Ref) {
    if pp.push.is_none() {
        pp.push = Some(doc.register(flate_obj(b"q\n")));
    }
    if pp.pop.is_none() {
        pp.pop = Some(doc.register(flate_obj(b"Q\n")));
    }
    (pp.push.unwrap_or((0, 0)), pp.pop.unwrap_or((0, 0)))
}

/// pdf-lib's `PDFPageLeaf.normalize` (only what changes the file): a single `/Contents` stream wrapped in an array,
/// the contents wrapped with `q` / `Q` streams, `/Resources` (inherited ones moved to the page) with direct
/// `/Font`, `/XObject` and `/ExtGState` dictionaries, and an `/Annots` array.
fn normalize_page(doc: &mut LibDoc, page: Ref, pp: &mut PushPop) -> bool {
    let Some(mut d) = doc.get(page).and_then(Obj::as_dict).cloned() else {
        return false;
    };
    if let Some(cv) = d.get("Contents").cloned() {
        if matches!(doc.lookup(&cv), Obj::Stream(_)) {
            d.set("Contents", Obj::Arr(vec![cv]));
        }
    }
    let (push, pop) = push_pop(doc, pp);
    match d.get("Contents").cloned() {
        Some(Obj::Arr(mut a)) => {
            a.insert(0, Obj::Ref(push.0, push.1));
            a.push(Obj::Ref(pop.0, pop.1));
            d.set("Contents", Obj::Arr(a));
        }
        Some(Obj::Ref(n, g)) => {
            if let Some(Obj::Arr(a)) = doc.get_mut((n, g)) {
                a.insert(0, Obj::Ref(push.0, push.1));
                a.push(Obj::Ref(pop.0, pop.1));
            }
        }
        _ => {}
    }
    let pt = d.get("Parent").cloned();
    let mut raw_res: Option<Obj> = d.get("Resources").cloned();
    if raw_res.is_none() {
        let mut node = pt.and_then(|p| p.as_ref());
        for _ in 0..64 {
            let Some(r) = node else { break };
            let Some(nd) = doc.get(r).and_then(Obj::as_dict) else { break };
            if let Some(v) = nd.get("Resources") {
                raw_res = Some(v.clone());
                break;
            }
            node = nd.get("Parent").and_then(|p| p.as_ref());
        }
    }
    let mut res = match raw_res.as_ref().map(|v| doc.lookup(v)) {
        Some(Obj::Dict(dd)) => dd.clone(),
        _ => Dict::new(),
    };
    for key in ["Font", "XObject", "ExtGState"] {
        let val = match res.get(key).map(|v| doc.lookup(v)) {
            Some(Obj::Dict(dd)) => dd.clone(),
            _ => Dict::new(),
        };
        res.set(key, Obj::Dict(val));
    }
    d.set("Resources", Obj::Dict(res));
    let ann_ok = d.get("Annots").is_some_and(|v| matches!(doc.lookup(v), Obj::Arr(_)));
    if !ann_ok {
        d.set("Annots", Obj::Arr(Vec::new()));
    }
    doc.put(page, Obj::Dict(d));
    true
}

/// The `XObject` dictionary of a page's resources (after `normalize_page`) with one name set.
fn page_new_xobject(doc: &mut LibDoc, page: Ref, base: &str, target: Ref, rng: &mut Rng) -> Option<String> {
    let mut d = doc.get(page).and_then(Obj::as_dict)?.clone();
    let mut res = d.get("Resources").and_then(Obj::as_dict)?.clone();
    let mut xd = match res.get("XObject") {
        Some(Obj::Dict(dd)) => dd.clone(),
        Some(Obj::Ref(n, g)) => doc.get((*n, *g)).and_then(Obj::as_dict).cloned()?,
        _ => Dict::new(),
    };
    let name = loop {
        let nm = format!("{base}-{}", rng.next_name());
        if !xd.has(&nm) {
            break nm;
        }
    };
    xd.set(&name, Obj::Ref(target.0, target.1));
    res.set("XObject", Obj::Dict(xd));
    d.set("Resources", Obj::Dict(res));
    doc.put(page, Obj::Dict(d));
    Some(name)
}

/// pdf-lib's context RNG for XObject names (`SimpleRNG.withSeed(1)`, `nextInt` = `frac(sin(seed++) * 10000)`);
/// `uniqueKey(tag)` formats `tag-floor(nextInt * 10^10)`.
struct Rng {
    seed: f64,
}

impl Rng {
    fn new() -> Rng {
        Rng { seed: 1.0 }
    }
    fn next_name(&mut self) -> String {
        let x = self.seed.sin() * 10000.0;
        self.seed += 1.0;
        let r = x - x.floor();
        let n = (r * 10_000_000_000.0).floor().clamp(0.0, 9_999_999_999.0);
        format!("{n:.0}")
    }
}

fn slot_write(doc: &mut LibDoc, slot: &ResSlot, res: Dict) {
    write_res(doc, slot, res);
}

/// Add the next `McPic{n}` name to the `XObject` resources of the content that draws the object.
fn add_named_picture(doc: &mut LibDoc, pc: &PageContent, host_key: &str, target: Ref) -> Option<String> {
    let slot = resource_slot(doc, pc, host_key, &mut Vec::new())?;
    let mut res = read_res(doc, &slot)?;
    let (xref, mut xd) = match res.get("XObject") {
        Some(Obj::Ref(n, g)) => {
            let r = (*n, *g);
            match doc.get(r) {
                Some(Obj::Dict(d)) => (Some(r), d.clone()),
                _ => {
                    res.set("XObject", Obj::Dict(Dict::new()));
                    (None, Dict::new())
                }
            }
        }
        Some(Obj::Dict(d)) => (None, d.clone()),
        _ => {
            res.set("XObject", Obj::Dict(Dict::new()));
            (None, Dict::new())
        }
    };
    let mut n = 0usize;
    let name = loop {
        n += 1;
        let nm = format!("McPic{n}");
        if !xd.has(&nm) {
            break nm;
        }
    };
    xd.set(&name, Obj::Ref(target.0, target.1));
    match xref {
        Some(r) => {
            doc.put(r, Obj::Dict(xd));
        }
        None => {
            res.set("XObject", Obj::Dict(xd));
            slot_write(doc, &slot, res);
        }
    }
    Some(name)
}

/// Make sure the content's `/Font` dictionary has `name` (embedding pdf-lib's standard Helvetica once per build).
fn ensure_font(doc: &mut LibDoc, pc: &PageContent, host_key: &str, name: &str, helv: &mut Option<Ref>) -> bool {
    let Some(slot) = resource_slot(doc, pc, host_key, &mut Vec::new()) else {
        return false;
    };
    let Some(mut res) = read_res(doc, &slot) else {
        return false;
    };
    let (fref, mut fd) = match res.get("Font") {
        Some(Obj::Ref(n, g)) => {
            let r = (*n, *g);
            match doc.get(r) {
                Some(Obj::Dict(d)) => (Some(r), d.clone()),
                _ => {
                    res.set("Font", Obj::Dict(Dict::new()));
                    (None, Dict::new())
                }
            }
        }
        Some(Obj::Dict(d)) => (None, d.clone()),
        _ => {
            res.set("Font", Obj::Dict(Dict::new()));
            (None, Dict::new())
        }
    };
    if !fd.has(name) {
        let hr = match *helv {
            Some(r) => r,
            None => {
                let r = doc.register(Obj::Dict(
                    Dict::new()
                        .with("Type", Obj::name("Font"))
                        .with("Subtype", Obj::name("Type1"))
                        .with("BaseFont", Obj::name("Helvetica"))
                        .with("Encoding", Obj::name("WinAnsiEncoding")),
                ));
                *helv = Some(r);
                r
            }
        };
        fd.set(name, Obj::Ref(hr.0, hr.1));
        match fref {
            Some(r) => {
                doc.put(r, Obj::Dict(fd));
            }
            None => {
                res.set("Font", Obj::Dict(fd));
                slot_write(doc, &slot, res);
            }
        }
    }
    true
}

fn copy_obj(src: &LibDoc, val: &Obj, dst: &mut LibDoc, map: &mut HashMap<Ref, Ref>, budget: &mut usize, depth: usize) -> Obj {
    if depth > 64 || *budget == 0 {
        return Obj::Null;
    }
    match val {
        Obj::Ref(n, g) => {
            let key = (*n, *g);
            if let Some(r) = map.get(&key) {
                return Obj::Ref(r.0, r.1);
            }
            *budget = budget.saturating_sub(1);
            let r = dst.next_ref();
            map.insert(key, r);
            let copied = match src.get(key) {
                Some(o) => copy_obj(src, o, dst, map, budget, depth.saturating_add(1)),
                None => Obj::Null,
            };
            dst.put(r, copied.clone());
            Obj::Ref(r.0, r.1)
        }
        Obj::Dict(d) => {
            let mut out = Dict::new();
            for (k, v) in &d.0 {
                out.set(k, copy_obj(src, v, dst, map, budget, depth.saturating_add(1)));
            }
            Obj::Dict(out)
        }
        Obj::Arr(a) => {
            let mut out = Vec::with_capacity(a.len());
            for x in a {
                out.push(copy_obj(src, x, dst, map, budget, depth.saturating_add(1)));
            }
            Obj::Arr(out)
        }
        Obj::Stream(s) => {
            let mut d = Dict::new();
            for (k, v) in &s.dict.0 {
                d.set(k, copy_obj(src, v, dst, map, budget, depth.saturating_add(1)));
            }
            Obj::Stream(Box::new(Stream { dict: d, data: s.data.clone() }))
        }
        other => other.clone(),
    }
}

/// Embed page 0 of a pasted one-page PDF as a form XObject clipped to `box`, as pdf-lib's `embedPage` writes it:
/// the source page's own entries (inherited ones moved to it, `/Parent` dropped) are copied into this document,
/// normalized (`q`/`Q` wrapped), its content streams decoded and joined with a newline after each, and a form
/// stream `Type/XObject, Subtype/Form, FormType 1, BBox, Matrix, Resources` registered.
fn embed_pasted_page(doc: &mut LibDoc, pdf: &str, box_: [f64; 4], pp: &mut PushPop) -> Option<Ref> {
    let src_bytes = from_b64(pdf);
    let src = LibDoc::parse(&src_bytes).ok()?;
    if src.is_encrypted() {
        return None;
    }
    let page_ref = *src.pages().first()?;
    let mut page = src.get(page_ref).and_then(Obj::as_dict)?.clone();
    for k in ["Resources", "MediaBox", "CropBox", "Rotate"] {
        if page.get(k).is_none() {
            if let Some(v) = src.inherited(&page, k) {
                page.set(k, v.clone());
            }
        }
    }
    page.delete("Parent");
    let mut map: HashMap<Ref, Ref> = HashMap::new();
    let mut budget = 500_000usize;
    let copied = copy_obj(&src, &Obj::Dict(page), doc, &mut map, &mut budget, 0);
    let Obj::Dict(pd) = copied else { return None };
    let new_page = doc.register(Obj::Dict(pd));
    if !normalize_page(doc, new_page, pp) {
        return None;
    }
    let pd = doc.get(new_page).and_then(Obj::as_dict)?.clone();
    let raw_contents = pd.get("Contents");
    let has_contents = raw_contents.is_some_and(|v| !matches!(doc.lookup(v), Obj::Null));
    if !has_contents {
        return None;
    }
    let parts = content_streams(doc, &pd);
    let mut data: Vec<u8> = Vec::new();
    for part in parts {
        let Obj::Stream(s) = &part.stream else {
            return None;
        };
        let decoded = decode_stream(s)?;
        data.extend_from_slice(&decoded);
        data.push(b'\n');
    }
    let res_obj = match pd.get("Resources").map(|v| doc.lookup(v)) {
        Some(Obj::Dict(dd)) => Obj::Dict(dd.clone()),
        _ => Obj::Dict(Dict::new()),
    };
    let z = deflate(&data);
    let mut dict = Dict::new();
    dict.set("Type", Obj::name("XObject"));
    dict.set("Subtype", Obj::name("Form"));
    dict.set("FormType", Obj::Num(1.0));
    dict.set("BBox", Obj::nums(&[box_[0], box_[1], box_[2], box_[3]]));
    dict.set("Matrix", Obj::nums(&[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
    dict.set("Resources", res_obj);
    dict.set("Filter", Obj::Name("FlateDecode".into()));
    dict.set("Length", Obj::Num(z.len() as f64));
    Some(doc.register(Obj::Stream(Box::new(Stream { dict, data: z }))))
}

fn paste_key(a: &AddedPdf) -> String {
    format!("{}|{}", a.pdf, a.box_.iter().map(|x| ns(*x)).collect::<Vec<_>>().join(","))
}

/// `buildWorking(lib, bytes, states)`: the PDF with every sheet's edits written in (`states`: page index → state).
/// Refuses encrypted and signed files (`BuildError::Blocked`), and reports every edit that could not be written.
pub fn build_working(bytes: &[u8], states: &[(usize, BaseState)]) -> Result<Working, BuildError> {
    let mut doc = LibDoc::parse(bytes).map_err(BuildError::Parse)?;
    if let Some(why) = edit_blocker(&doc) {
        return Err(BuildError::Blocked(why));
    }
    let mut refused: Vec<BuildRefusal> = Vec::new();
    let mut missing: Vec<BuildMissing> = Vec::new();
    let mut pasted_refs: HashMap<String, Ref> = HashMap::new();
    let mut pp = PushPop { push: None, pop: None };
    let mut normalized_pages: HashSet<usize> = HashSet::new();
    let mut helv: Option<Ref> = None;
    let mut rng = Rng::new();
    let mut pages = 0usize;
    let page_count = doc.pages().len();
    let states: Vec<(usize, BaseState)> = states.to_vec();
    for (index, st0) in &states {
        let index = *index;
        if is_empty_base(Some(st0)) || index >= page_count {
            continue;
        }
        pages += 1;
        let mut st = st0.clone();
        if !st.o.is_empty() {
            let Ok(pc) = read_page(&doc, index) else {
                continue;
            };
            let keys: Vec<String> = st.o.keys().cloned().collect();
            // replacement pictures: embedded first, named in the resources of the content that draws the old one
            for key in &keys {
                let Some(e) = st.o.get(key) else { continue };
                let Some(img_src) = e.img.clone() else { continue };
                if e.del {
                    continue;
                }
                let obj = pc.by_key.get(key).and_then(|i| pc.objects.get(*i));
                let info = image_info(&img_src);
                let ok = obj.is_some_and(|o| o.kind == ObjectKind::Image) && info.is_some();
                if !ok {
                    refused.push(BuildRefusal { page: index, key: key.clone(), why: "picture".into() });
                    continue;
                }
                let obj = obj.cloned();
                let (Some(obj), Some(info)) = (obj, info) else {
                    refused.push(BuildRefusal { page: index, key: key.clone(), why: "picture".into() });
                    continue;
                };
                let Some(img_ref) = crate::image::embed(&mut doc, &info) else {
                    refused.push(BuildRefusal { page: index, key: key.clone(), why: "picture".into() });
                    continue;
                };
                match add_named_picture(&mut doc, &pc, &obj.where_key, img_ref) {
                    Some(name) => {
                        if let Some(ed) = st.o.get_mut(key) {
                            ed.img_name = Some(name);
                            ed.img_w = Some(f64::from(info.width));
                            ed.img_h = Some(f64::from(info.height));
                        }
                    }
                    None => refused.push(BuildRefusal { page: index, key: key.clone(), why: "picture".into() }),
                }
            }
            // words with letters their font lacks: Helvetica (standard, never embedded) named in that content's fonts
            for key in &keys {
                let Some(e) = st.o.get(key) else { continue };
                let Some(text) = e.text.clone() else { continue };
                if e.del {
                    continue;
                }
                let obj = pc.by_key.get(key).and_then(|i| pc.objects.get(*i));
                let Some(obj) = obj else { continue };
                if obj.kind != ObjectKind::Text {
                    continue;
                }
                let Some(info) = obj.info.clone() else { continue };
                if info.problem.is_some() || info.encode(&text).missing.is_empty() {
                    continue;
                }
                if ensure_font(&mut doc, &pc, &obj.where_key, "McHelv", &mut helv) {
                    if let Some(ed) = st.o.get_mut(key) {
                        ed.fb_name = Some("McHelv".into());
                    }
                }
            }
            let r = page_edits(&pc, &st);
            for x in r.refused {
                refused.push(BuildRefusal { page: index, key: x.key, why: x.why });
            }
            for x in r.missing {
                missing.push(BuildMissing { page: index, key: x.key, chars: x.chars });
            }
            let res = apply_edits(&mut doc, &pc, &r.edits);
            if let Some(why) = res.refused {
                refused.push(BuildRefusal { page: index, key: "*".into(), why });
            }
        }
        if !st.add.is_empty() {
            let mut names: HashMap<String, String> = HashMap::new();
            let adds = st.add.clone();
            for a in &adds {
                let Added::Pdf(p) = a else { continue };
                let key = paste_key(p);
                let form_ref = match pasted_refs.get(&key).copied() {
                    Some(r) => Some(r),
                    None => match embed_pasted_page(&mut doc, &p.pdf, p.box_, &mut pp) {
                        Some(r) => {
                            pasted_refs.insert(key, r);
                            Some(r)
                        }
                        None => None,
                    },
                };
                let Some(form_ref) = form_ref else {
                    refused.push(BuildRefusal { page: index, key: format!("a:{}", p.id), why: "paste".into() });
                    continue;
                };
                if !normalized_pages.contains(&index) {
                    if let Some(page_ref) = doc.pages().get(index).copied() {
                        normalize_page(&mut doc, page_ref, &mut pp);
                    }
                    normalized_pages.insert(index);
                }
                let Some(page_ref) = doc.pages().get(index).copied() else {
                    refused.push(BuildRefusal { page: index, key: format!("a:{}", p.id), why: "paste".into() });
                    continue;
                };
                match page_new_xobject(&mut doc, page_ref, "McPaste", form_ref, &mut rng) {
                    Some(name) => {
                        names.insert(p.id.clone(), name);
                    }
                    None => refused.push(BuildRefusal { page: index, key: format!("a:{}", p.id), why: "paste".into() }),
                }
            }
            let bytes_added = added_bytes(&adds, &names);
            if let Err(e) = append_content(&mut doc, index, &bytes_added) {
                return Err(BuildError::Parse(e));
            }
        }
    }
    crate::image::finish(&mut doc);
    let out_bytes = doc.save();
    Ok(Working { bytes: out_bytes, doc, refused, missing, pages })
}

// ---- geometry as shown (edits applied) -------------------------------------------------------------

fn find_op_vals(c: &crate::base_content::Content, i: usize, nodes: Option<&BTreeMap<usize, Vec<f64>>>) -> Vec<f64> {
    let o = c.ops.get(i);
    let Some(o) = o else { return Vec::new() };
    if let Some(n) = nodes.and_then(|m| m.get(&i)) {
        if n.len() == o.args.len() {
            return n.clone();
        }
    }
    o.args.iter().map(|a| a.as_num().unwrap_or(f64::NAN)).collect()
}

fn path_from_ops(pc: &PageContent, obj: &ContentObject, nodes: &BTreeMap<usize, Vec<f64>>) -> Vec<PathSeg> {
    let Some(c) = pc.contents.get(&obj.where_key) else {
        return Vec::new();
    };
    let ctm = obj.ctm;
    let mut d: Vec<PathSeg> = Vec::new();
    let mut cur = [0.0, 0.0];
    let mut start = [0.0, 0.0];
    for i in obj.first..obj.last {
        let Some(o) = c.ops.get(i) else { continue };
        let a = find_op_vals(c, i, Some(nodes));
        let p = |x: f64, y: f64| apply(&ctm, x, y);
        match o.op.as_str() {
            "re" => {
                if a.len() >= 4 {
                    let (x, y, w, h) = (a[0], a[1], a[2], a[3]);
                    let (p0, p1, p2, p3) = (p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h));
                    d.push(PathSeg::Move(p0[0], p0[1]));
                    d.push(PathSeg::Line(p1[0], p1[1]));
                    d.push(PathSeg::Line(p2[0], p2[1]));
                    d.push(PathSeg::Line(p3[0], p3[1]));
                    d.push(PathSeg::Close);
                    cur = [x, y];
                    start = [x, y];
                }
            }
            "m" => {
                if a.len() >= 2 {
                    let q = p(a[0], a[1]);
                    d.push(PathSeg::Move(q[0], q[1]));
                    cur = [a[0], a[1]];
                    start = [a[0], a[1]];
                }
            }
            "l" => {
                if a.len() >= 2 {
                    let q = p(a[0], a[1]);
                    d.push(PathSeg::Line(q[0], q[1]));
                    cur = [a[0], a[1]];
                }
            }
            "c" => {
                if a.len() >= 6 {
                    let (q1, q2, q3) = (p(a[0], a[1]), p(a[2], a[3]), p(a[4], a[5]));
                    d.push(PathSeg::Curve(q1[0], q1[1], q2[0], q2[1], q3[0], q3[1]));
                    cur = [a[4], a[5]];
                }
            }
            "v" => {
                if a.len() >= 4 {
                    let (q1, q2) = (p(cur[0], cur[1]), p(a[0], a[1]));
                    let q3 = p(a[2], a[3]);
                    d.push(PathSeg::Curve(q1[0], q1[1], q2[0], q2[1], q3[0], q3[1]));
                    cur = [a[2], a[3]];
                }
            }
            "y" => {
                if a.len() >= 4 {
                    let q1 = p(a[0], a[1]);
                    let q2 = p(a[2], a[3]);
                    d.push(PathSeg::Curve(q1[0], q1[1], q2[0], q2[1], q2[0], q2[1]));
                    cur = [a[2], a[3]];
                }
            }
            "h" => {
                d.push(PathSeg::Close);
                cur = start;
            }
            _ => {}
        }
    }
    d
}

/// `objectGeom(pc, obj, e)`: the object's page-space path (M/L/C/Z) with its point edits and move applied.
pub fn object_geom(pc: &PageContent, obj: &ContentObject, e: &BaseEdit) -> Vec<PathSeg> {
    let d = match obj.kind {
        ObjectKind::Path | ObjectKind::Clip => match &e.nodes {
            Some(n) if !n.is_empty() => path_from_ops(pc, obj, n),
            _ => obj.d.clone(),
        },
        _ => {
            let b = obj.bbox;
            vec![PathSeg::Move(b[0], b[1]), PathSeg::Line(b[2], b[1]), PathSeg::Line(b[2], b[3]), PathSeg::Line(b[0], b[3]), PathSeg::Close]
        }
    };
    match &e.t {
        Some(t) => d.iter().map(|c| map_cmd(c, t)).collect(),
        None => d,
    }
}

fn box_of_d(d: &[PathSeg]) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut add = |x: f64, y: f64| {
        if x < b[0] {
            b[0] = x;
        }
        if y < b[1] {
            b[1] = y;
        }
        if x > b[2] {
            b[2] = x;
        }
        if y > b[3] {
            b[3] = y;
        }
    };
    for c in d {
        match c {
            PathSeg::Move(x, y) | PathSeg::Line(x, y) => add(*x, *y),
            PathSeg::Curve(a, b2, c2, d2, e, f) => {
                add(*a, *b2);
                add(*c2, *d2);
                add(*e, *f);
            }
            PathSeg::Close => {}
        }
    }
    b
}

/// One subpath of `flattenD`: its points and whether it was closed (closed ones repeat their first point).
#[derive(Debug, Clone, PartialEq)]
pub struct Polyline {
    pub points: Vec<[f64; 2]>,
    pub closed: bool,
}

/// `flattenD(d, 8)`.
pub fn flatten_d(d: &[PathSeg]) -> Vec<Polyline> {
    flatten_d_steps(d, 8)
}

/// `flattenD(d, steps)`: flatten M/L/C/Z into polylines (one per subpath; closed ones repeat their first point).
pub fn flatten_d_steps(d: &[PathSeg], steps: usize) -> Vec<Polyline> {
    let mut out: Vec<Polyline> = Vec::new();
    let mut cur: Option<[f64; 2]> = None;
    let mut poly: Option<usize> = None;
    let mut start: Option<[f64; 2]> = None;
    for c in d {
        match c {
            PathSeg::Move(x, y) => {
                out.push(Polyline { points: vec![[*x, *y]], closed: false });
                poly = Some(out.len().saturating_sub(1));
                cur = Some([*x, *y]);
                start = Some([*x, *y]);
            }
            _ => {
                let Some(pi) = poly else { continue };
                match c {
                    PathSeg::Line(x, y) => {
                        if let Some(p) = out.get_mut(pi) {
                            p.points.push([*x, *y]);
                        }
                        cur = Some([*x, *y]);
                    }
                    PathSeg::Curve(x1, y1, x2, y2, x3, y3) => {
                        let [cx, cy] = cur.unwrap_or([0.0, 0.0]);
                        for k in 1..=steps {
                            let t = k as f64 / steps as f64;
                            let u = 1.0 - t;
                            let x = u * u * u * cx + 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t * x3;
                            let y = u * u * u * cy + 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t * y3;
                            if let Some(p) = out.get_mut(pi) {
                                p.points.push([x, y]);
                            }
                        }
                        cur = Some([*x3, *y3]);
                    }
                    PathSeg::Close => {
                        let s = start.unwrap_or([0.0, 0.0]);
                        if let Some(p) = out.get_mut(pi) {
                            p.points.push([s[0], s[1]]);
                            p.closed = true;
                        }
                        cur = Some([s[0], s[1]]);
                    }
                    PathSeg::Move(..) => {}
                }
            }
        }
    }
    out
}

fn seg_dist(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l = dx * dx + dy * dy;
    let t = if l != 0.0 && !l.is_nan() { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

fn inside(polys: &[Polyline], p: [f64; 2], even_odd: bool) -> bool {
    let mut wind = 0i64;
    let mut cross = 0i64;
    for poly in polys {
        for pair in poly.points.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if (a[1] <= p[1]) != (b[1] <= p[1]) {
                let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                if x > p[0] {
                    cross += 1;
                    wind += if b[1] > a[1] { 1 } else { -1 };
                }
            }
        }
    }
    if even_odd { cross.rem_euclid(2) == 1 } else { wind != 0 }
}

/// What a shown item is (`shown`'s `kind`: `'shape' | 'picture' | 'text' | 'pasted'`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShownKind {
    Shape,
    Picture,
    Text,
    Pasted,
}

impl ShownKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ShownKind::Shape => "shape",
            ShownKind::Picture => "picture",
            ShownKind::Text => "text",
            ShownKind::Pasted => "pasted",
        }
    }
}

/// One pickable object as shown (`shown`): page objects with their edit, plus added paths and pasted pieces.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownItem {
    pub key: String,
    pub kind: ShownKind,
    /// the page object's id (`pc.by_id` / `pc.objects[i].id`) for an original object; `None` for an added item
    pub obj_id: Option<usize>,
    /// index into `BaseState::add` for an added item; `None` for an original object
    pub added_index: Option<usize>,
    pub e: BaseEdit,
    pub d: Vec<PathSeg>,
    pub box_: [f64; 4],
    pub clip: Option<[f64; 4]>,
    pub lw: f64,
    pub fills: bool,
    /// `it.evenOdd || it.obj?.evenOdd` (used when testing whether a point is inside a filled path)
    pub even_odd: bool,
}

impl ShownItem {
    /// The test/oracle projection of a shown item.
    pub fn to_json(&self, state: Option<&BaseState>) -> Value {
        let mut m = Map::new();
        m.insert("key".into(), Value::String(self.key.clone()));
        m.insert("kind".into(), Value::String(self.kind.as_str().into()));
        m.insert("d".into(), Value::Array(self.d.iter().map(path_seg_json).collect()));
        m.insert("box".into(), nums_json(&self.box_));
        m.insert(
            "clip".into(),
            match self.clip {
                Some(c) => nums_json(&c),
                None => Value::Null,
            },
        );
        m.insert("lw".into(), num_json(self.lw));
        m.insert("fills".into(), Value::Bool(self.fills));
        m.insert("evenOdd".into(), Value::Bool(self.even_odd));
        m.insert("e".into(), self.e.to_json());
        if let Some(idx) = self.added_index {
            let added = state.and_then(|s| s.add.get(idx)).map(Added::to_json).unwrap_or(Value::Null);
            m.insert("added".into(), added);
        } else {
            m.insert("added".into(), Value::Null);
        }
        Value::Object(m)
    }
}

fn is_gone(pc: &PageContent, st: Option<&BaseState>, o: &ContentObject) -> bool {
    let Some(st) = st else { return false };
    let mut p = o.parent;
    for _ in 0..64 {
        let Some(pid) = p else { break };
        let Some(&idx) = pc.by_id.get(&pid) else { break };
        let Some(f) = pc.objects.get(idx) else { break };
        if st.o.get(&f.key).is_some_and(|e| e.del) {
            return true;
        }
        p = f.parent;
    }
    false
}

/// `shown(pc, st, kinds)`: the objects you can pick, as shown: kinds `shape` | `picture` | `text` (forms are picked
/// through what they hold; pasted pieces are always pickable).
pub fn shown(pc: &PageContent, st: Option<&BaseState>, kinds: &[&str]) -> Vec<ShownItem> {
    let want: HashSet<&str> = kinds.iter().copied().collect();
    let empty = BaseEdit::default();
    let mut out: Vec<ShownItem> = Vec::new();
    for o in &pc.objects {
        let kind = match o.kind {
            ObjectKind::Path => Some((ShownKind::Shape, "shape")),
            ObjectKind::Image => Some((ShownKind::Picture, "picture")),
            ObjectKind::Text => Some((ShownKind::Text, "text")),
            ObjectKind::Form => Some((ShownKind::Shape, "form")),
            _ => None,
        };
        let Some((kind, kname)) = kind else { continue };
        if kname == "form" || !want.contains(kname) {
            continue;
        }
        if o.kind == ObjectKind::Path && o.clip.is_some() {
            continue;
        }
        let e = st.and_then(|s| s.o.get(&o.key)).unwrap_or(&empty);
        if e.del || is_gone(pc, st, o) {
            continue;
        }
        let d = object_geom(pc, o, e);
        let clip = o.clip_box.map(|cb| match &e.t {
            Some(t) => {
                let p0 = apply(t, cb[0], cb[1]);
                let p1 = apply(t, cb[2], cb[3]);
                box_of_d(&[PathSeg::Move(p0[0], p0[1]), PathSeg::Line(p1[0], p1[1])])
            }
            None => cb,
        });
        let mut box_ = box_of_d(&d);
        if let Some(c) = clip {
            box_ = [box_[0].max(c[0]), box_[1].max(c[1]), box_[2].min(c[2]), box_[3].min(c[3])];
        }
        if box_[0] > box_[2] || box_[1] > box_[3] {
            continue;
        }
        let lw = e.lw.unwrap_or(o.lw);
        let fills = o.kind != ObjectKind::Path
            || o.fill_rgb.is_some()
            || o.paint.as_deref().and_then(|p| p.chars().next()).is_some_and(|c| matches!(c, 'f' | 'F' | 'B' | 'b'));
        out.push(ShownItem {
            key: o.key.clone(),
            kind,
            obj_id: Some(o.id),
            added_index: None,
            e: e.clone(),
            d,
            box_,
            clip,
            lw,
            fills,
            even_odd: o.even_odd,
        });
    }
    if let Some(st) = st {
        for (idx, a) in st.add.iter().enumerate() {
            match a {
                Added::Pdf(p) => {
                    let d = pasted_d(p);
                    out.push(ShownItem {
                        key: format!("a:{}", p.id),
                        kind: ShownKind::Pasted,
                        obj_id: None,
                        added_index: Some(idx),
                        e: empty.clone(),
                        box_: box_of_d(&d),
                        d,
                        clip: None,
                        lw: 0.0,
                        fills: true,
                        even_odd: false,
                    });
                }
                Added::Path(p) => {
                    if want.contains("shape") {
                        out.push(ShownItem {
                            key: format!("a:{}", p.id),
                            kind: ShownKind::Shape,
                            obj_id: None,
                            added_index: Some(idx),
                            e: empty.clone(),
                            d: p.d.clone(),
                            box_: box_of_d(&p.d),
                            clip: None,
                            lw: p.lw.unwrap_or(1.0),
                            fills: p.fill.as_deref().is_some_and(|s| !s.is_empty()),
                            even_odd: p.even_odd,
                        });
                    }
                }
            }
        }
    }
    out
}

/// `hitTest(list, p, tol)`: the topmost object under a page-space point (within tol).
pub fn hit_test(list: &[ShownItem], p: [f64; 2], tol: f64) -> Option<&ShownItem> {
    for it in list.iter().rev() {
        let pad = tol + it.lw / 2.0;
        if p[0] < it.box_[0] - pad || p[0] > it.box_[2] + pad || p[1] < it.box_[1] - pad || p[1] > it.box_[3] + pad {
            continue;
        }
        if it.kind != ShownKind::Shape {
            return Some(it);
        }
        let polys = flatten_d(&it.d);
        if it.fills && inside(&polys, p, it.even_odd) {
            return Some(it);
        }
        for poly in &polys {
            for pair in poly.points.windows(2) {
                if seg_dist(p, pair[0], pair[1]) <= pad {
                    return Some(it);
                }
            }
        }
    }
    None
}

/// `inRect(list, r, crossing)`: objects a marquee takes — inside it (window) or touching its box (crossing).
pub fn in_rect(list: &[ShownItem], r: [f64; 4], crossing: bool) -> Vec<&ShownItem> {
    let x0 = r[0].min(r[2]);
    let y0 = r[1].min(r[3]);
    let x1 = r[0].max(r[2]);
    let y1 = r[1].max(r[3]);
    list.iter()
        .filter(|it| {
            if crossing {
                it.box_[0] <= x1 && it.box_[2] >= x0 && it.box_[1] <= y1 && it.box_[3] >= y0
            } else {
                it.box_[0] >= x0 && it.box_[1] >= y0 && it.box_[2] <= x1 && it.box_[3] <= y1
            }
        })
        .collect()
}

/// `boxOf(items)`: the bounding box of the given items (or `None` when there are none).
pub fn box_of(items: &[&ShownItem]) -> Option<[f64; 4]> {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for it in items {
        b[0] = b[0].min(it.box_[0]);
        b[1] = b[1].min(it.box_[1]);
        b[2] = b[2].max(it.box_[2]);
        b[3] = b[3].max(it.box_[3]);
    }
    if b[0].is_finite() { Some(b) } else { None }
}

/// One overlay outline path (`outline` display-list item).
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineItem {
    pub d: Vec<PathSeg>,
    pub stroke: String,
    pub w: f64,
    pub alpha: f64,
    pub fill: Option<String>,
    pub falpha: f64,
}

impl OutlineItem {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("k".into(), Value::String("path".into()));
        m.insert("d".into(), Value::Array(self.d.iter().map(path_seg_json).collect()));
        m.insert("stroke".into(), Value::String(self.stroke.clone()));
        m.insert("w".into(), num_json(self.w));
        m.insert("alpha".into(), num_json(self.alpha));
        m.insert(
            "fill".into(),
            match &self.fill {
                Some(s) => Value::String(s.clone()),
                None => Value::Null,
            },
        );
        m.insert("falpha".into(), num_json(self.falpha));
        Value::Object(m)
    }
}

/// `outline(items, color, T, w)`: outlines of the given objects as a display list (for the overlay), moved by `T`
/// while dragging.
pub fn outline(items: &[&ShownItem], color: &str, t: Option<&Matrix>, w: f64) -> Vec<OutlineItem> {
    items
        .iter()
        .map(|it| OutlineItem {
            d: match t {
                Some(m) => it.d.iter().map(|c| map_cmd(c, m)).collect(),
                None => it.d.clone(),
            },
            stroke: color.to_string(),
            w,
            alpha: 1.0,
            fill: None,
            falpha: 0.0,
        })
        .collect()
}

// ---- point editing ---------------------------------------------------------------------------------

/// A point of a path as shown: `anchor` or `handle`; `handle`s hang from the anchor `to` (for drawing its line).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Anchor,
    Handle,
}

impl NodeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            NodeKind::Anchor => "anchor",
            NodeKind::Handle => "handle",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// op index
    pub i: usize,
    /// point pair index in the op
    pub j: usize,
    pub x: f64,
    pub y: f64,
    pub kind: NodeKind,
    /// the anchor a handle hangs from (handles only; may be `None` before any anchor)
    pub to: Option<[f64; 2]>,
}

impl Node {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("i".into(), Value::from(self.i));
        m.insert("j".into(), Value::from(self.j));
        m.insert("x".into(), num_json(self.x));
        m.insert("y".into(), num_json(self.y));
        m.insert("kind".into(), Value::String(self.kind.as_str().into()));
        if self.kind == NodeKind::Handle {
            m.insert(
                "to".into(),
                match self.to {
                    Some(p) => nums_json(&p),
                    None => Value::Null,
                },
            );
        }
        Value::Object(m)
    }
}

/// `nodesOf(pc, obj, e)`: a path's points as shown: anchors and Bézier handles. Rectangles have no points here.
pub fn nodes_of(pc: &PageContent, obj: &ContentObject, e: &BaseEdit) -> Vec<Node> {
    if obj.kind != ObjectKind::Path {
        return Vec::new();
    }
    let Some(c) = pc.contents.get(&obj.where_key) else {
        return Vec::new();
    };
    let m = mul(&obj.ctm, e.t.as_ref().unwrap_or(&I));
    let mut out: Vec<Node> = Vec::new();
    let mut cur: Option<[f64; 2]> = None;
    for i in obj.first..obj.last {
        let Some(o) = c.ops.get(i) else { continue };
        let a = find_op_vals(c, i, e.nodes.as_ref());
        let p = |k: usize| -> [f64; 2] {
            let x = a.get(2 * k).copied().unwrap_or(f64::NAN);
            let y = a.get(2 * k + 1).copied().unwrap_or(f64::NAN);
            apply(&m, x, y)
        };
        match o.op.as_str() {
            "m" | "l" => {
                let pt = p(0);
                out.push(Node { i, j: 0, x: pt[0], y: pt[1], kind: NodeKind::Anchor, to: None });
                cur = Some(pt);
            }
            "c" => {
                let h1 = p(0);
                let h2 = p(1);
                let pt = p(2);
                out.push(Node { i, j: 0, x: h1[0], y: h1[1], kind: NodeKind::Handle, to: cur });
                out.push(Node { i, j: 1, x: h2[0], y: h2[1], kind: NodeKind::Handle, to: Some(pt) });
                out.push(Node { i, j: 2, x: pt[0], y: pt[1], kind: NodeKind::Anchor, to: None });
                cur = Some(pt);
            }
            "v" => {
                let h2 = p(0);
                let pt = p(1);
                out.push(Node { i, j: 0, x: h2[0], y: h2[1], kind: NodeKind::Handle, to: Some(pt) });
                out.push(Node { i, j: 1, x: pt[0], y: pt[1], kind: NodeKind::Anchor, to: None });
                cur = Some(pt);
            }
            "y" => {
                let h1 = p(0);
                let pt = p(1);
                out.push(Node { i, j: 0, x: h1[0], y: h1[1], kind: NodeKind::Handle, to: cur });
                out.push(Node { i, j: 1, x: pt[0], y: pt[1], kind: NodeKind::Anchor, to: None });
                cur = Some(pt);
            }
            _ => {}
        }
    }
    out
}

/// `moveNode(pc, obj, e, node, to)`: move one point to a page-space place → the object's new `nodes`. An anchor
/// drags the handles that touch it along, so the curve keeps its shape around the point.
pub fn move_node(pc: &PageContent, obj: &ContentObject, e: &BaseEdit, node: &Node, to: [f64; 2]) -> BTreeMap<usize, Vec<f64>> {
    let mut nodes = e.nodes.clone().unwrap_or_default();
    let Some(c) = pc.contents.get(&obj.where_key) else {
        return nodes;
    };
    let m = mul(&obj.ctm, e.t.as_ref().unwrap_or(&I));
    let Some(mi) = inv(&m) else {
        return nodes;
    };
    let u = apply(&mi, to[0], to[1]);
    let vals = |idx: usize, nodes: &BTreeMap<usize, Vec<f64>>| -> Option<Vec<f64>> {
        let o = c.ops.get(idx)?;
        Some(match nodes.get(&idx) {
            Some(v) if v.len() == o.args.len() => v.clone(),
            _ => o.args.iter().map(|a| a.as_num().unwrap_or(f64::NAN)).collect(),
        })
    };
    let Some(mut v) = vals(node.i, &nodes) else {
        return nodes;
    };
    let (Some(ox), Some(oy)) = (v.get(2 * node.j).copied(), v.get(2 * node.j + 1).copied()) else {
        return nodes;
    };
    if let Some(slot) = v.get_mut(2 * node.j) {
        *slot = u[0];
    }
    if let Some(slot) = v.get_mut(2 * node.j + 1) {
        *slot = u[1];
    }
    let dx = u[0] - ox;
    let dy = u[1] - oy;
    let op = c.ops.get(node.i).map(|o| o.op.as_str()).unwrap_or("");
    if node.kind == NodeKind::Anchor {
        if op == "c" {
            if let Some(x) = v.get_mut(2) {
                *x += dx;
            }
            if let Some(y) = v.get_mut(3) {
                *y += dy;
            }
        } else if op == "v" {
            if let Some(x) = v.get_mut(0) {
                *x += dx;
            }
            if let Some(y) = v.get_mut(1) {
                *y += dy;
            }
        }
        let nx_i = node.i.saturating_add(1);
        if nx_i < obj.last {
            if let Some(nx) = c.ops.get(nx_i) {
                if nx.op == "c" || nx.op == "y" {
                    if let Some(mut w) = vals(nx_i, &nodes) {
                        if let Some(x) = w.get_mut(0) {
                            *x += dx;
                        }
                        if let Some(y) = w.get_mut(1) {
                            *y += dy;
                        }
                        nodes.insert(nx_i, w);
                    }
                }
            }
        }
    }
    nodes.insert(node.i, v);
    nodes
}

// ---- markups into the page -------------------------------------------------------------------------

fn seg_to_pathseg(s: &Seg) -> PathSeg {
    match s {
        Seg::M(x, y) => PathSeg::Move(*x, *y),
        Seg::L(x, y) => PathSeg::Line(*x, *y),
        Seg::C(a, b, c, d, e, f) => PathSeg::Curve(*a, *b, *c, *d, *e, *f),
        Seg::Z => PathSeg::Close,
    }
}

/// `contentFromList(list, paper, idOf)`: a markup's display list (`shapes`) → paths for the page, or `None` when it
/// cannot go in as plain line work (text, pictures, see-through colour, the highlighter's multiply).
pub fn content_from_list<F: FnMut(usize) -> String>(list: &[Item], paper: &str, id_of: &mut F) -> Option<Vec<Added>> {
    let mut out: Vec<Added> = Vec::new();
    let mut k = 0usize;
    for it in list {
        let Item::Path(p) = it else {
            return None;
        };
        if p.blend == Some("multiply") {
            return None;
        }
        let stroke = p
            .stroke
            .as_deref()
            .filter(|s| !s.is_empty())
            .filter(|_| p.w > 0.0)
            .map(|s| if s == "paper" { paper.to_string() } else { s.to_string() });
        let fill = p
            .fill
            .as_deref()
            .filter(|s| !s.is_empty())
            .filter(|_| p.falpha > 0.0)
            .map(|s| if s == "paper" { paper.to_string() } else { s.to_string() });
        let opaque = |a: f64| a >= 0.999;
        if (stroke.is_some() && !opaque(p.alpha)) || (fill.is_some() && !opaque(p.falpha)) {
            return None;
        }
        if stroke.is_none() && fill.is_none() {
            continue;
        }
        if let Some(s) = &stroke {
            if !is_hex_lower(s) {
                return None;
            }
        }
        if let Some(s) = &fill {
            if !is_hex_lower(s) {
                return None;
            }
        }
        let id = id_of(k);
        k += 1;
        let a = AddedPath {
            id,
            d: p.d.iter().map(seg_to_pathseg).collect(),
            stroke: stroke.clone(),
            fill: fill.clone(),
            lw: Some(if stroke.is_some() { p.w } else { 0.0 }),
            cap: if p.cap == "round" { Some("round".into()) } else { None },
            join: if p.join == "round" { Some("round".into()) } else { None },
            dash: p.dash.clone(),
            even_odd: p.rule == Some("evenodd"),
        };
        out.push(Added::Path(a));
    }
    if out.is_empty() { None } else { Some(out) }
}

// ---- content-clip.js: copying selected page content -------------------------------------------------------------

fn is_leaf(kind: ObjectKind) -> bool {
    matches!(kind, ObjectKind::Path | ObjectKind::Image | ObjectKind::Text | ObjectKind::Shading)
}

/// `isolateState(pc, st, keys)`: the page's edits with every object that is not selected taken out. `o` keeps its
/// edits (moves, colours, words) and gains `del` for each other path, picture, run of text and colour blend; `add`
/// keeps only the selected added items. Clip paths stay (they cut what they always cut). An object whose removal
/// would not write (split between two of the page's content streams, a font that can't be rewritten) stays too: the
/// copy's box cuts it off when it is outside the box.
pub fn isolate_state(pc: &PageContent, st: &BaseState, keys: &[String]) -> BaseState {
    let want: HashSet<&str> = keys.iter().map(String::as_str).collect();
    let mut next = st.clone();
    let page = pc.contents.get("page");
    let fits = |ed: &Edit| {
        ed.key != "page" || page.is_none_or(|pg| pg.segments.len() < 2 || pg.segments.iter().any(|g| ed.s >= g.s && ed.e <= g.e))
    };
    for o in &pc.objects {
        if !is_leaf(o.kind) || (o.kind == ObjectKind::Path && o.clip.is_some()) || want.contains(o.key.as_str()) {
            continue;
        }
        let mut e = next.o.get(&o.key).cloned().unwrap_or_default();
        e.del = true;
        let r = object_edits(pc, o, &to_obj_edit(&e));
        if r.refused.is_some() || !r.edits.iter().all(fits) {
            continue; // the same trial the Content tool makes before every change
        }
        next.o.insert(o.key.clone(), e);
    }
    next.add.retain(|a| want.contains(format!("a:{}", a.id()).as_str()));
    next
}

/// `copyContent(lib, bytes, index, pc, st, items, {source, sheet, rotate})`: the selected objects (`items` from
/// `shown`) of page `index` as a content clip, or the refusal (`empty`, `big`, a blocker, `unreadable`).
#[allow(clippy::too_many_arguments)]
pub fn copy_content(
    bytes: &[u8],
    index: usize,
    pc: &PageContent,
    st: &BaseState,
    items: &[&ShownItem],
    source: &str,
    sheet: &str,
    rotate: f64,
    now_ms: f64,
) -> Result<Value, String> {
    if items.is_empty() {
        return Err("empty".to_string());
    }
    let mut box_ = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for it in items {
        box_[0] = box_[0].min(it.box_[0]);
        box_[1] = box_[1].min(it.box_[1]);
        box_[2] = box_[2].max(it.box_[2]);
        box_[3] = box_[3].max(it.box_[3]);
    }
    // a stroke's half width sits outside its path's box
    let pad = items.iter().map(|it| if it.lw == 0.0 || it.lw.is_nan() { 0.0 } else { it.lw } / 2.0 + 0.5).fold(f64::NEG_INFINITY, f64::max);
    box_[0] -= pad;
    box_[1] -= pad;
    box_[2] += pad;
    box_[3] += pad;
    if !(box_[2] > box_[0] && box_[3] > box_[1]) {
        return Err("empty".to_string());
    }
    let keys: Vec<String> = items.iter().map(|it| it.key.clone()).collect();
    let iso = isolate_state(pc, st, &keys);
    let w = match build_working(bytes, &[(index, iso)]) {
        Ok(w) => w,
        Err(e) => return Err(e.code().to_string()),
    };
    let pdf = crate::pages::single_page_pdf(&w.doc, index, box_, now_ms)?;
    if pdf.len() as f64 > cc_markup::content_clip::MAX_CONTENT_BYTES {
        return Err("big".to_string());
    }
    let mut kinds = Map::new();
    for it in items {
        let k = it.kind.as_str();
        let n = kinds.get(k).and_then(Value::as_u64).unwrap_or(0) + 1;
        kinds.insert(k.to_string(), Value::from(n));
    }
    Ok(serde_json::json!({
        "format": cc_markup::content_clip::CONTENT_FORMAT, "v": 1,
        "source": clip_str(source, 80), "sheet": clip_str(sheet, 80),
        "at": cc_markup::js::to_iso(now_ms).unwrap_or_default(),
        "pdf": to_b64(&pdf), "box": [box_[0], box_[1], box_[2], box_[3]],
        "rotate": norm_rotate(rotate), "n": items.len(), "kinds": Value::Object(kinds),
    }))
}
