//! `cadpdf.js` — a drawing's sheets as a vector PDF, so the marked PDF works from a DWG / DXF without anyone plotting
//! first (TakeoffCraft 0.7 TD.6). The result goes through `pdfmarks.js` (`pdfWithMarks`) like any PDF: same marks,
//! same legends, same quantities.
//!
//!   cad_sheets_pdf(set, indexes) → CadPdf { bytes, pages }   page j of the PDF is sheet pages[j]
//!   remap_state(state, hash, pages) → the takeoff's marks, notes and scales, keyed to those pages
//!
//! Each page is the sheet's page (points, y up: the same user space the marks are in), drawn from the same compiled
//! content the sheet shows on screen (dwg-compile.js batches): lines and fills as vector paths, text in Helvetica
//! (characters it has no glyph for print as "?"), a layout's viewports clipped, the layers the layer panel hides left
//! out. It is not CadCraft's plot: no plot style tables, pen assignments or CTB; lines are black or the drawing's
//! colour darkened for white paper, weights from the drawing's own (lineweights).

use serde_json::{Map, Value};

use cc_takeoff::cadset::layer_shown;
use cc_takeoff::jsmath::{atan2, cos, sin};
use cc_takeoff::jv;

use crate::pdfmarks::{Canvas, Font, Rgb, win_ansi};
use crate::pdfw::{Content, PO, Writer};

const PT_MM: f64 = 72.0 / 25.4;

/// A drawing's sheets as one PDF: the bytes and the sheet index of each page.
#[derive(Debug, Clone)]
pub struct CadPdf {
    pub bytes: Vec<u8>,
    pub pages: Vec<usize>,
}

fn get<'a>(v: Option<&'a Value>, k: &str) -> Option<&'a Value> {
    v.and_then(Value::as_object).and_then(|o| o.get(k))
}
fn arr<'a>(v: Option<&'a Value>, k: &str) -> &'a [Value] {
    get(v, k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}
fn num(v: Option<&Value>) -> f64 {
    jv::num(v).unwrap_or(f64::NAN)
}
fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}
fn str_of(v: Option<&Value>) -> String {
    jv::to_string(v)
}

/// `Math.hypot(a, b) || 1`.
fn scale_of(m: &[f64; 6]) -> f64 {
    let h = cc_m3d::js::hypot2(m[0], m[1]);
    if h == 0.0 || h.is_nan() { 1.0 } else { h }
}

/// `Math.max(a, b)` (NaN wins, as in JS).
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

fn mat6(v: Option<&Value>) -> [f64; 6] {
    let a = v.and_then(Value::as_array);
    let at = |i: usize| a.and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(f64::NAN);
    [at(0), at(1), at(2), at(3), at(4), at(5)]
}

fn lin(v: f64) -> f64 {
    let v = v / 255.0;
    if v <= 0.039_28 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// `colorOf(c)`: 'ink' → black; other colours darkened when pale (as the sheet on screen does), as 0..1 rgb.
fn color_of(c: &Value) -> Rgb {
    let s = c.as_str().unwrap_or("");
    let hex = {
        let b = s.as_bytes();
        b.len() == 7 && b.first() == Some(&b'#') && b.get(1..).is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit))
    };
    if s == "ink" || !hex {
        return (0.0, 0.0, 0.0);
    }
    let at = |i: usize| -> f64 { s.get(i..i.saturating_add(2)).and_then(|h| u8::from_str_radix(h, 16).ok()).map_or(0.0, |n| f64::from(n)) };
    let v = [at(1), at(3), at(5)];
    let l = 0.2126 * lin(v[0]) + 0.7152 * lin(v[1]) + 0.0722 * lin(v[2]);
    let f = |x: f64| if l > 0.6 { x * 0.55 } else { x } / 255.0;
    (f(v[0]), f(v[1]), f(v[2]))
}

/// `sheet.space` (the JS sheet carries the compiled space; the Rust set record keeps it in `cad.drawing.spaces`).
fn space_of<'a>(cad: &'a Value, sheet: &'a Value) -> Option<&'a Value> {
    if let Some(sp) = get(Some(sheet), "space")
        && sp.is_object()
    {
        return Some(sp);
    }
    let spaces = get(Some(cad), "drawing").and_then(|d| get(Some(d), "spaces")).and_then(Value::as_array)?;
    if let Some(key) = get(Some(sheet), "key").and_then(Value::as_str)
        && let Some(sp) = spaces.iter().find(|s| get(Some(s), "key").and_then(Value::as_str) == Some(key))
    {
        return Some(sp);
    }
    let i = get(Some(sheet), "index").and_then(Value::as_f64)?;
    if i >= 0.0 && i.fract() == 0.0 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let idx = i as usize;
        spaces.get(idx)
    } else {
        None
    }
}

/// Draw one space: `m` = its world → page matrix; `paper` = the layout's own lines (their weights are paper
/// millimetres), else hairlines. `vp` is the viewport the space is drawn through (model space in a layout).
fn draw_space(cv: &mut Canvas, cad: &Value, sp: &Value, m: &[f64; 6], vp: Option<&Value>, paper: bool, pat: &str) {
    let s = scale_of(m);
    let frozen: &[Value] = vp.map(|v| arr(Some(v), "frozen")).unwrap_or(&[]);
    let handles = get(Some(cad), "layerHandles");
    let mut texts: Vec<(&Value, Rgb)> = Vec::new();
    for b in arr(Some(sp), "batches") {
        let layer = str_of(get(Some(b), "layer"));
        if !layer_shown(cad, &layer) {
            continue;
        }
        if !frozen.is_empty() {
            let handle = get(handles, &layer).map(|h| str_of(Some(h))).unwrap_or_default();
            if !handle.is_empty() && frozen.iter().any(|f| str_of(Some(f)) == handle) {
                continue;
            }
        }
        let (r, g, bl) = color_of(get(Some(b), "color").unwrap_or(&Value::Null));
        let mut ops = Content::default();
        ops.op("q", &[]);
        ops.op("cm", m);
        ops.op("J", &[1.0]);
        ops.op("j", &[1.0]);
        ops.op("RG", &[r, g, bl]);
        ops.op("rg", &[r, g, bl]);
        let mut any = false;
        for f in arr(Some(b), "fills") {
            ops.op("q", &[]);
            if truthy(get(Some(f), "pattern")) {
                ops.op_name("gs", pat, &[]);
            }
            for ring in arr(Some(f), "rings") {
                let Some(ring) = ring.as_array() else { continue };
                if ring.len() < 6 {
                    continue;
                }
                let at = |i: usize| ring.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
                ops.op("m", &[at(0), at(1)]);
                let mut i = 2usize;
                while i + 1 < ring.len() {
                    ops.op("l", &[at(i), at(i + 1)]);
                    i = i.saturating_add(2);
                }
                ops.op("h", &[]);
            }
            ops.op("f*", &[]);
            ops.op("Q", &[]);
            any = true;
        }
        if !arr(Some(b), "lines").is_empty() {
            let lw0 = get(Some(b), "lw").filter(|v| !v.is_null()).and_then(Value::as_f64).unwrap_or(0.25);
            let lw = js_max(0.25, if paper { lw0 * PT_MM } else { lw0 * PT_MM * 0.5 }) / s;
            ops.op("w", &[lw]);
            for pl in arr(Some(b), "lines") {
                let Some(a) = pl.as_array() else { continue };
                if a.len() < 4 {
                    continue;
                }
                let at = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
                ops.op("m", &[at(0), at(1)]);
                let mut i = 2usize;
                while i + 1 < a.len() {
                    ops.op("l", &[at(i), at(i + 1)]);
                    i = i.saturating_add(2);
                }
            }
            ops.op("S", &[]);
            any = true;
        }
        ops.op("Q", &[]);
        if any {
            cv.c.bytes.extend_from_slice(&ops.bytes);
        }
        if !arr(Some(b), "texts").is_empty() {
            texts.push((b, (r, g, bl)));
        }
    }
    for (b, (r, g, bl)) in texts {
        for t in arr(Some(b), "texts") {
            let tx = num(get(Some(t), "x"));
            let ty = num(get(Some(t), "y"));
            let x = m[0] * tx + m[2] * ty + m[4];
            let y = m[1] * tx + m[3] * ty + m[5];
            let size = num(get(Some(t), "h")) * s;
            let Some(Value::String(raw)) = get(Some(t), "s") else { continue };
            if !(size >= 0.5) || size > 2000.0 || raw.is_empty() {
                continue;
            }
            let ang = atan2(m[1], m[0]) + num(get(Some(t), "rot"));
            let text = win_ansi(raw);
            let w = Font::Regular.width(&text, size);
            let ha = num(get(Some(t), "ha"));
            let va = num(get(Some(t), "va"));
            let dx = if ha == 1.0 {
                -w / 2.0
            } else if ha == 2.0 {
                -w
            } else {
                0.0
            };
            let dy = if va == 3.0 {
                -size * 0.75
            } else if va == 2.0 {
                -size * 0.35
            } else {
                0.0
            };
            let c = cos(ang);
            let sn = sin(ang);
            cv.text(&text, x + dx * c - dy * sn, y + dx * sn + dy * c, size, Font::Regular, (r, g, bl), ang * 180.0 / std::f64::consts::PI);
        }
    }
}

/// `String(name).replace(/\.(dwg|dxf)$/i, '')`.
fn title_of(name: &str) -> String {
    for ext in [".dwg", ".dxf"] {
        if name.len() >= ext.len() {
            let at = name.len() - ext.len();
            if name.get(at..).is_some_and(|tail| tail.eq_ignore_ascii_case(ext)) {
                return name.get(..at).unwrap_or("").to_string();
            }
        }
    }
    name.to_string()
}

/// The sheet labels of `indexes` in order: `sheet.info.label` (the drawing's own name for the sheet, "Model" or the
/// layout's tab name), else the sheet's `name`.
pub fn cad_sheet_labels(set: &Value, indexes: &[usize]) -> Vec<String> {
    let cad = get(Some(set), "cad");
    let sheets = arr(cad, "sheets");
    indexes
        .iter()
        .filter_map(|i| sheets.get(*i))
        .map(|s| {
            let label = get(get(Some(s), "info"), "label").and_then(Value::as_str).unwrap_or("");
            if label.is_empty() { str_of(get(Some(s), "name")) } else { label.to_string() }
        })
        .collect()
}

/// `cadSheetsPdf`: sheets `indexes` of the drawing as one PDF. → the bytes and `pages` (the sheet index of each
/// page, in order; a missing sheet is skipped).
pub fn cad_sheets_pdf(set: &Value, indexes: &[usize]) -> CadPdf {
    let cad = get(Some(set), "cad").cloned().unwrap_or(Value::Null);
    let sheets = arr(Some(&cad), "sheets");
    let spaces = get(Some(&cad), "drawing").and_then(|d| get(Some(d), "spaces")).and_then(Value::as_array);
    let model_space = spaces.and_then(|sp| sp.iter().find(|s| get(Some(s), "kind").and_then(Value::as_str) == Some("model")));
    let name = str_of(get(Some(set), "name"));

    let mut writer = Writer::new(1);
    let pages_n = writer.alloc();
    let helv = writer.add(&PO::dict(vec![
        ("Type", PO::name("Font")),
        ("Subtype", PO::name("Type1")),
        ("BaseFont", PO::name("Helvetica")),
        ("Encoding", PO::name("WinAnsiEncoding")),
    ]));
    let helv_b = writer.add(&PO::dict(vec![
        ("Type", PO::name("Font")),
        ("Subtype", PO::name("Type1")),
        ("BaseFont", PO::name("Helvetica-Bold")),
        ("Encoding", PO::name("WinAnsiEncoding")),
    ]));

    let mut kids: Vec<PO> = Vec::new();
    let mut page_list: Vec<usize> = Vec::new();
    for &idx in indexes {
        let Some(sheet) = sheets.get(idx) else { continue };
        let width = js_max(1.0, num(get(Some(sheet), "width")));
        let height = js_max(1.0, num(get(Some(sheet), "height")));
        let mut cv = Canvas::new();
        let pat = cv.gs(&mut writer, 0.18);
        let t0 = mat6(get(Some(sheet), "toPage"));
        let kind = get(Some(sheet), "kind").and_then(Value::as_str).unwrap_or("");
        if kind == "model" {
            if let Some(sp) = space_of(&cad, sheet) {
                draw_space(&mut cv, &cad, sp, &t0, None, false, &pat);
            }
        } else {
            for v in arr(Some(sheet), "viewports") {
                let Some(ms) = model_space else { break };
                let rect = get(Some(v), "rect");
                let x0 = t0[0] * num(get(rect, "x0")) + t0[4];
                let y0 = t0[3] * num(get(rect, "y0")) + t0[5];
                let x1 = t0[0] * num(get(rect, "x1")) + t0[4];
                let y1 = t0[3] * num(get(rect, "y1")) + t0[5];
                cv.c.op("q", &[]);
                cv.c.op("re", &[x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs()]);
                cv.c.op("W", &[]);
                cv.c.op("n", &[]);
                draw_space(&mut cv, &cad, ms, &mat6(get(Some(v), "m")), Some(v), false, &pat);
                cv.c.op("Q", &[]);
            }
            if let Some(sp) = space_of(&cad, sheet) {
                draw_space(&mut cv, &cad, sp, &t0, None, true, &pat);
            }
        }
        let content = writer.add_stream(vec![], &cv.c.bytes);
        let fonts: Vec<(String, PO)> =
            cv.fonts.iter().map(|(f, n)| (n.clone(), if *f == Font::Regular { helv.clone() } else { helv_b.clone() })).collect();
        let page = PO::dict(vec![
            ("Type", PO::name("Page")),
            ("Parent", PO::Ref(pages_n, 0)),
            ("MediaBox", PO::Arr(vec![PO::Num(0.0), PO::Num(0.0), PO::Num(width), PO::Num(height)])),
            ("Resources", PO::dict(vec![("Font", PO::Dict(fonts)), ("ExtGState", PO::Dict(cv.ext_g_states.clone()))])),
            ("Contents", PO::Arr(vec![content])),
        ]);
        kids.push(writer.add(&page));
        page_list.push(idx);
    }
    let count = kids.len() as f64;
    let mut pages_body = Vec::new();
    crate::pdfw::write(&mut pages_body, &PO::dict(vec![("Type", PO::name("Pages")), ("Kids", PO::Arr(kids)), ("Count", PO::Num(count))]));
    writer.put(pages_n, 0, pages_body);
    let catalog = writer.add(&PO::dict(vec![("Type", PO::name("Catalog")), ("Pages", PO::Ref(pages_n, 0))]));
    let title: Vec<u8> = win_ansi(&title_of(&name)).chars().filter_map(crate::stdfont::winansi).collect();
    let info = writer.add(&PO::dict(vec![("Title", PO::Str(title))]));
    let bytes = writer.finish(&[], vec![("Root", catalog), ("Info", info)]);
    CadPdf { bytes, pages: page_list }
}

/// The takeoff's state for the PDF `cad_sheets_pdf` made: sheets "<hash>:<index>" become "<hash>:<page>" (page j =
/// the j-th sheet drawn); marks, notes and scales of sheets that were not drawn are left out. A new object: the
/// takeoff itself is untouched.
pub fn remap_state(state: &Value, hash: &str, pages: &[usize]) -> Value {
    let mut to: Map<String, Value> = Map::new();
    for (j, idx) in pages.iter().enumerate() {
        to.insert(format!("{hash}:{idx}"), Value::String(format!("{hash}:{j}")));
    }
    let mut sheets = Map::new();
    if let Some(old) = get(Some(state), "sheets").and_then(Value::as_object) {
        for (k, v) in old {
            if let Some(nk) = to.get(k) {
                sheets.insert(str_of(Some(nk)), v.clone());
            }
        }
    }
    let mapped = |list: &[Value]| -> Vec<Value> {
        let mut out = Vec::new();
        for item in list {
            let sheet = str_of(get(Some(item), "sheet"));
            if let Some(nk) = to.get(&sheet) {
                let mut m = item.clone();
                if let Some(o) = m.as_object_mut() {
                    o.insert("sheet".into(), nk.clone());
                }
                out.push(m);
            }
        }
        out
    };
    let marks = mapped(arr(Some(state), "marks"));
    let notes = mapped(arr(Some(state), "notes"));
    let mut out = match state {
        Value::Object(o) => o.clone(),
        _ => Map::new(),
    };
    out.insert("sheets".into(), Value::Object(sheets));
    out.insert("marks".into(), Value::Array(marks));
    out.insert("notes".into(), Value::Array(notes));
    Value::Object(out)
}
