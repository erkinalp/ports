//! `report/doc-pdf.js` — a document's blocks (`md-blocks.js` parseMarkdown) as a PDF 1.4, written by hand: no
//! library, no compression, the Core 14 fonts Helvetica / -Bold / -Oblique / -BoldOblique and Courier in
//! WinAnsiEncoding (a character outside Windows-1252 prints "?" and is counted in `missing`).
//!
//!   doc_pdf(blocks, opts)         → { bytes, pages, missing, rows }
//!   doc_pdf_fonts(blocks, opts, fonts) → the same, characters outside WinAnsi print in the first font that has them,
//!       embedded and subset; Arabic is joined and right-to-left text is ordered (bidi.js)
//!   text_width(s, size, bold)     → the Helvetica advance width (in points)
//!   font_kinds(text)              → the font kinds this text needs from FONT_FILES ('latin', 'rtl', 'thai', 'cjk'),
//!       in the order to try them
//!   rows = every table body row [{ table, row, page (0-based), x0, y0, x1, y1 (points) }], for page links
//! Headings, paragraphs with bold / italic / code runs (wrapped at words), bullet and numbered lists, quotes, rules,
//! and tables (columns sized to their contents, cells wrapped, the header row repeated on each page, numbers
//! right-aligned). Footer on every page: `footer` left, "n / of" right.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use crate::bidi::{bidi_line, is_rtl_code, shape_arabic};
use crate::font::cp1252;
use crate::js::{is_ws, len16, slice16, to_fixed, to_js_string, trim, trim_end, truthy};
use crate::pdf_font::{FontUse, PdfObject, PdfParts, Ttf, font_objects};
use serde_json::{Value, json};

// Helvetica advance widths, characters 32-126 (the Core 14 AFM)
const HW: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278,
    278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722,
    667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556,
    556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
// Helvetica-Bold advance widths (1/1000 em), characters 32-126 (Adobe's Core 14 AFM); oblique faces share the
// upright widths
const HBW: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333,
    333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722,
    667, 944, 667, 667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611,
    611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

const K: f64 = 72.0 / 25.4;

/// Files of the fonts a page can call on, under assets/vendor.
pub const FONT_FILES: &[(&str, &str)] = &[
    ("latin", "liberation-sans/current/LiberationSans-Regular.ttf"),
    ("rtl", "rtl-sans/current/DejaVuSans.ttf"),
    ("thai", "thai-sans/current/NotoSansThai-VF.ttf"),
    ("cjk", "cjk-sans/current/CadCraftCJKSans-Regular.ttf"),
];

fn doc_sub(ch: char) -> Option<&'static str> {
    Some(match ch {
        '−' => "-",
        '≤' => "<=",
        '≥' => ">=",
        '→' => "->",
        '\u{00A0}' => " ",
        _ => return None,
    })
}

fn is_core(ch: char) -> bool {
    let c = ch as u32;
    (32..=126).contains(&c) || (0xA0..=0xFF).contains(&c) || cp1252(ch).is_some() || doc_sub(ch).is_some()
}

/// `textWidth(s, size, bold)`.
pub fn text_width(s: &str, size: f64, bold: bool) -> f64 {
    let mut w = 0.0f64;
    for ch in s.chars() {
        let cp = ch as u32;
        let c: u32 = if cp <= 0xffff { cp } else { 0xD800 + ((cp - 0x10000) >> 10) };
        w += f64::from(if (32..=126).contains(&c) { HW[(c - 32) as usize] } else { 556 });
    }
    w / 1000.0 * size * if bold { 1.05 } else { 1.0 }
}

fn bold_width(s: &str, size: f64) -> f64 {
    let mut w = 0.0f64;
    for ch in s.chars() {
        let cp = ch as u32;
        let c: u32 = if cp <= 0xffff { cp } else { 0xD800 + ((cp - 0x10000) >> 10) };
        w += f64::from(if (32..=126).contains(&c) { HBW[(c - 32) as usize] } else { 611 });
    }
    w / 1000.0 * size
}

/// The font kinds this text needs from FONT_FILES ('latin', 'rtl', 'thai', 'cjk'), in the order to try them.
pub fn font_kinds(text: &str) -> Vec<&'static str> {
    let mut need = [false; 4]; // latin, rtl, thai, cjk
    for ch in text.chars() {
        if is_core(ch) {
            continue;
        }
        let c = ch as u32;
        if c < 32 {
            continue;
        }
        if is_rtl_code(c) {
            need[1] = true;
        } else if (0x0E00..=0x0E7F).contains(&c) {
            need[2] = true;
        } else if (0x3000..=0x30FF).contains(&c)
            || (0x3400..=0x9FFF).contains(&c)
            || (0xAC00..=0xD7AF).contains(&c)
            || (0x1100..=0x11FF).contains(&c)
            || (0xF900..=0xFAFF).contains(&c)
            || (0xFF00..=0xFFEF).contains(&c)
        {
            need[3] = true;
        } else if c <= 0x052F || (0x1E00..=0x20CF).contains(&c) {
            need[0] = true;
        } else {
            need[1] = true; // Armenian, Georgian, symbols: DejaVu Sans has many of them
        }
    }
    let keys = ["latin", "rtl", "thai", "cjk"];
    keys.iter().enumerate().filter(|(i, _)| need[*i]).map(|(_, k)| *k).collect()
}

fn font_of(r: &Value) -> &'static str {
    if truthy(r.get("code")) {
        "F5"
    } else if truthy(r.get("b")) && truthy(r.get("i")) {
        "F4"
    } else if truthy(r.get("b")) {
        "F2"
    } else if truthy(r.get("i")) {
        "F3"
    } else {
        "F1"
    }
}

fn base_width(s: &str, size: f64, r: &Value) -> f64 {
    if truthy(r.get("code")) {
        s.chars().count() as f64 * 0.6 * size
    } else if truthy(r.get("b")) {
        bold_width(s, size)
    } else {
        text_width(s, size, false)
    }
}

fn num(v: f64) -> String {
    let x = if v.abs() < 5e-5 { 0.0 } else { v };
    let s = to_fixed(x, 3);
    let mut t = s.as_str();
    while t.ends_with('0') {
        t = &t[..t.len().saturating_sub(1)];
    }
    if t.ends_with('.') {
        t = &t[..t.len().saturating_sub(1)];
    }
    if t.is_empty() { "0".into() } else { t.to_string() }
}

/// A PDF literal string of `s` (WinAnsi; a character outside it prints "?" and counts in `miss`).
fn lit(s: &str, miss: &mut usize) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        let rep: Vec<char> = match doc_sub(ch) {
            Some(x) => x.chars().collect(),
            None => vec![ch],
        };
        for c in rep {
            let mapped = cp1252(c).map(u32::from);
            let mut code = mapped.unwrap_or(c as u32);
            if code > 255 || ((0x80..=0x9f).contains(&code) && mapped.is_none()) || code < 32 {
                code = 63;
                *miss += 1;
            }
            if code == 40 || code == 41 || code == 92 {
                out.push('\\');
                out.push(char::from_u32(code).unwrap_or('?'));
            } else if code > 126 {
                out.push('\\');
                out.push_str(&format!("{code:03o}"));
            } else {
                out.push(char::from_u32(code).unwrap_or('?'));
            }
        }
    }
    format!("({out})")
}

fn s_of(v: &Value) -> String {
    match v.get("s") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(x) => to_js_string(x),
    }
}

fn js_max_list(a: f64, b: f64) -> f64 {
    crate::js::max(a, b)
}

fn merge_run(base: &Value, r0: &Value) -> Value {
    let mut m = base.as_object().cloned().unwrap_or_default();
    if let Some(o) = r0.as_object() {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

fn with_bold(r: &Value) -> Value {
    let mut m = r.as_object().cloned().unwrap_or_default();
    m.insert("b".into(), Value::Bool(true));
    Value::Object(m)
}

/// `s.split(/(\s+)/)` with the empty parts dropped (nothing reads them).
fn split_ws_keep(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_ws: Option<bool> = None;
    for ch in s.chars() {
        let w = is_ws(ch);
        if let Some(k) = cur_ws {
            if k != w {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
        }
        cur_ws = Some(w);
        cur.push(ch);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// `s.split(/\s+/)` (the empty parts are width 0, nothing reads them).
fn split_ws_noncap(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in s.chars() {
        if is_ws(ch) {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// `s.slice(start)` in UTF-16 code units (a surrogate pair cut at start is dropped whole).
fn slice16_from(s: &str, start: usize) -> String {
    let mut used = 0usize;
    let mut out = String::new();
    for c in s.chars() {
        let w = c.len_utf16();
        if used < start {
            used = used.saturating_add(w);
            continue;
        }
        used = used.saturating_add(w);
        out.push(c);
    }
    out
}

/// Options of `docPdf`: title, paper ('a4' | 'letter'), page numbering text, footer, producer.
pub struct DocOptions<'a> {
    pub title: &'a str,
    pub paper: &'a str,
    pub page: Option<&'a dyn Fn(usize, usize) -> String>,
    pub footer: &'a str,
    pub producer: &'a str,
}

impl Default for DocOptions<'_> {
    fn default() -> Self {
        DocOptions { title: "", paper: "a4", page: None, footer: "", producer: "CadCraft" }
    }
}

/// What `docPdf` returns.
#[derive(Debug, Clone)]
pub struct DocOutput {
    pub bytes: Vec<u8>,
    pub pages: usize,
    pub missing: usize,
    pub rows: Vec<Value>,
}

#[derive(Clone)]
struct Seg {
    s: String,
    f: i32,
}

struct Flow {
    size: f64,
    lead: f64,
    x: f64,
    width: f64,
    base: Value,
    before: f64,
    after: f64,
    marker: Option<String>,
}

struct Lay<'e, 't, 'p> {
    extras: &'e mut Vec<FontUse<'t>>,
    page: Option<&'p dyn Fn(usize, usize) -> String>,
    footer: String,
    title: String,
    miss: usize,
    pages: Vec<Vec<String>>,
    cur: usize,
    rows: Vec<Value>,
    w: f64,
    h: f64,
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    y: f64,
    table_no: i64,
}

impl<'e, 't, 'p> Lay<'e, 't, 'p> {
    fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.cur = self.pages.len().saturating_sub(1);
        self.y = self.top;
    }

    fn op(&mut self, s: String) {
        if let Some(p) = self.pages.get_mut(self.cur) {
            p.push(s);
        }
    }

    fn ensure(&mut self, h: f64) {
        if self.y - h < self.bottom {
            self.new_page();
        }
    }

    fn segs(&self, s: &str) -> Option<Vec<Seg>> {
        if self.extras.is_empty() || s.chars().all(|c| (0x20..=0x7e).contains(&(c as u32))) {
            return None;
        }
        let mut out: Vec<Seg> = Vec::new();
        for ch in s.chars() {
            let f: i32 = if is_core(ch) {
                -1
            } else {
                let cp = ch as u32;
                match self.extras.iter().position(|e| e.font.glyph(cp) != 0) {
                    Some(i) => i as i32,
                    None => -1,
                }
            };
            match out.last_mut() {
                Some(cur) if cur.f == f => cur.s.push(ch),
                _ => out.push(Seg { s: ch.to_string(), f }),
            }
        }
        Some(out)
    }

    fn width_of(&self, s: &str, size: f64, r: &Value) -> f64 {
        let Some(sg) = self.segs(s) else {
            return base_width(s, size, r);
        };
        let mut w = 0.0f64;
        for g in sg {
            if g.f < 0 {
                w += base_width(&g.s, size, r);
            } else if let Some(ft) = self.extras.get(g.f as usize) {
                let font = ft.font;
                let mut u = 0.0f64;
                for ch in g.s.chars() {
                    u += f64::from(font.advance(font.glyph(ch as u32)));
                }
                w += u / f64::from(font.units_per_em) * size;
            }
        }
        w
    }

    fn put_core(&mut self, s: &str, x: f64, yy: f64, size: f64, r: &Value) {
        let str_lit = lit(s, &mut self.miss);
        self.op(format!("BT /{} {} Tf {} {} Td {} Tj ET", font_of(r), num(size * K), num(x * K), num(yy * K), str_lit));
    }

    fn put(&mut self, s: &str, x: f64, yy: f64, size: f64, r: &Value) {
        let Some(sg) = self.segs(s) else {
            self.put_core(s, x, yy, size, r);
            return;
        };
        let mut at = x;
        for g in sg {
            if g.f < 0 {
                if !trim(&g.s).is_empty() {
                    self.put_core(&g.s, at, yy, size, r);
                }
            } else if let Some(ex) = self.extras.get_mut(g.f as usize) {
                let e = ex.encode(&g.s);
                self.miss += e.missing;
                let body = match e.ops {
                    Some(o) => o,
                    None => format!("<{}> Tj", e.hex),
                };
                self.op(format!("BT /X{} {} Tf {} {} Td {} ET", g.f, num(size * K), num(at * K), num(yy * K), body));
            }
            at += self.width_of(&g.s, size, r);
        }
    }

    fn rule(&mut self, x0: f64, x1: f64, yy: f64, wd: f64) {
        self.op(format!("{} w {} {} m {} {} l S", num(wd * K), num(x0 * K), num(yy * K), num(x1 * K), num(yy * K)));
    }

    fn piece(s: String, r: &Value, w: f64) -> Value {
        json!({ "s": s, "r": r.clone(), "w": w })
    }

    /// Runs → lines of pieces [{ s, r, w }] no wider than width (mm), font size in mm. Words never split unless
    /// longer than a line.
    fn wrap(&self, runs: &Value, width: f64, size: f64, base: &Value) -> Vec<Vec<Value>> {
        let mut lines: Vec<Vec<Value>> = vec![Vec::new()];
        let mut x = 0.0f64;
        let space = |r: &Value| self.width_of(" ", size, r);
        let arr = runs.as_array().cloned().unwrap_or_default();
        for r0 in &arr {
            let r = merge_run(base, r0);
            for p in split_ws_keep(&s_of(&r)) {
                if p.is_empty() {
                    continue;
                }
                if p.chars().all(is_ws) {
                    if x > 0.0 {
                        let w = space(&r);
                        if let Some(line) = lines.last_mut() {
                            line.push(Self::piece(" ".into(), &r, w));
                        }
                        x += w;
                    }
                    continue;
                }
                let mut word = p;
                let mut wd = self.width_of(&word, size, &r);
                if x + wd > width && x > 0.0 {
                    if let Some(ln) = lines.last_mut() {
                        while ln.last().and_then(|p| p.get("s").and_then(Value::as_str)) == Some(" ") {
                            ln.pop();
                        }
                    }
                    lines.push(Vec::new());
                    x = 0.0;
                }
                while wd > width && len16(&word) > 1 {
                    let mut n = len16(&word);
                    while n > 1 && self.width_of(&slice16(&word, n), size, &r) > width - x {
                        n -= 1;
                    }
                    let head = slice16(&word, n);
                    let hw = self.width_of(&head, size, &r);
                    if let Some(line) = lines.last_mut() {
                        line.push(Self::piece(head, &r, hw));
                    }
                    lines.push(Vec::new());
                    x = 0.0;
                    word = slice16_from(&word, n);
                    wd = self.width_of(&word, size, &r);
                }
                if let Some(line) = lines.last_mut() {
                    line.push(Self::piece(word, &r, wd));
                }
                x += wd;
            }
        }
        lines.into_iter().enumerate().filter(|(i, l)| !l.is_empty() || *i == 0).map(|(_, l)| l).collect()
    }

    fn line_w(l: &[Value]) -> f64 {
        l.iter().map(|p| p.get("w").and_then(Value::as_f64).unwrap_or(0.0)).sum()
    }

    fn draw_line(&mut self, mut l: Vec<Value>, x: f64, yy: f64, size: f64, align_in: &str, width: f64) {
        let mut align = align_in.to_string();
        if !self.extras.is_empty() {
            let arr = Value::Array(l.clone());
            let v = bidi_line(&arr, &|s, r| self.width_of(s, size, r));
            if !v.is_null() {
                if let Some(Value::Array(nl)) = v.get("line").cloned() {
                    l = nl;
                }
                let rtl = v.get("rtl").and_then(Value::as_bool).unwrap_or(false);
                if rtl && align == "l" && !width.is_nan() && width != 0.0 {
                    align = "r".into();
                }
            }
        }
        let lw = Self::line_w(&l);
        let mut at = match align.as_str() {
            "r" => x + width - lw,
            "c" => x + (width - lw) / 2.0,
            _ => x,
        };
        struct RunAcc {
            s: String,
            x: f64,
            r: Value,
        }
        let mut run: Option<RunAcc> = None;
        fn flush_run(lay: &mut Lay, run: &mut Option<RunAcc>, yy: f64, size: f64) {
            let acc = run.take();
            if let Some(a) = acc {
                if !trim(&a.s).is_empty() {
                    let text = trim_end(&a.s).to_string();
                    lay.put(&text, a.x, yy, size, &a.r);
                }
            }
        }
        for p in &l {
            let ps = p.get("s").and_then(Value::as_str).unwrap_or("").to_string();
            let pr = p.get("r").cloned().unwrap_or(Value::Null);
            match &mut run {
                Some(a) if font_of(&a.r) == font_of(&pr) => a.s.push_str(&ps),
                _ => {
                    flush_run(self, &mut run, yy, size);
                    run = Some(RunAcc { s: ps, x: at, r: pr });
                }
            }
            at += p.get("w").and_then(Value::as_f64).unwrap_or(0.0);
        }
        flush_run(self, &mut run, yy, size);
    }

    fn flow(&mut self, runs: &Value, o: &Flow) {
        let lines = self.wrap(runs, o.width, o.size, &o.base);
        let lh = o.size * o.lead;
        self.y -= o.before;
        for (i, l) in lines.iter().enumerate() {
            self.ensure(lh);
            self.y -= lh;
            let rtl = if self.extras.is_empty() {
                false
            } else {
                let arr = Value::Array(lines.first().cloned().unwrap_or_default());
                let v = bidi_line(&arr, &|_, _| 0.0);
                v.get("rtl").and_then(Value::as_bool).unwrap_or(false)
            };
            if i == 0 {
                if let Some(m) = &o.marker {
                    let mx = if rtl { o.x + o.width + 2.0 } else { o.x - 5.0 };
                    let mm = m.clone();
                    self.put(&mm, mx, self.y, o.size, &o.base);
                }
            }
            self.draw_line(l.clone(), o.x, self.y, o.size, "l", o.width);
        }
        self.y -= o.after;
    }

    fn runs_w(&self, runs: &Value, size: f64, bold: bool) -> f64 {
        let mut s = 0.0f64;
        if let Some(arr) = runs.as_array() {
            for r in arr {
                let rr = if bold { with_bold(r) } else { r.clone() };
                s += self.width_of(&s_of(&rr), size, &rr);
            }
        }
        s
    }

    fn longest_word(&self, runs: &Value, size: f64, bold: bool) -> f64 {
        let mut m = 0.0f64;
        if let Some(arr) = runs.as_array() {
            for r in arr {
                let rr = if bold { with_bold(r) } else { r.clone() };
                for wd in split_ws_noncap(&s_of(&rr)) {
                    let w = self.width_of(&wd, size, &rr);
                    if w > m {
                        m = w;
                    }
                }
            }
        }
        m
    }

    fn row_lines(&self, row: &[Value], cols: &[f64], size: f64, pad: f64, bold: bool) -> Vec<Vec<Vec<Value>>> {
        let base = if bold { json!({ "b": true }) } else { json!({}) };
        row.iter().enumerate().map(|(j, runs)| self.wrap(runs, cols.get(j).copied().unwrap_or(0.0) - 2.0 * pad, size, &base)).collect()
    }

    fn draw_row(&mut self, lines: &[Vec<Vec<Value>>], bold: bool, cols: &[f64], width: f64, align: &Value, size: f64, pad: f64, lh: f64) {
        let mut max_lines = 0usize;
        for cell in lines {
            max_lines = max_lines.max(cell.len());
        }
        let h = max_lines as f64 * lh + pad;
        let mut x = self.left;
        for (j, cell) in lines.iter().enumerate() {
            let colw = cols.get(j).copied().unwrap_or(0.0);
            let align_j = if bold { "l".to_string() } else { align.get(j).and_then(Value::as_str).unwrap_or("").to_string() };
            for (i, l) in cell.iter().enumerate() {
                let yy = self.y - pad / 2.0 - (i as f64 + 1.0) * lh + size * 0.3;
                self.draw_line(l.clone(), x + pad, yy, size, &align_j, colw - 2.0 * pad);
            }
            x += colw;
        }
        self.y -= h;
        self.rule(self.left, self.left + width, self.y, if bold { 0.35 } else { 0.12 });
    }

    fn table_block(&mut self, b: &Value) {
        let size = 3.1f64;
        let pad = 1.4f64;
        let lh = size * 1.35;
        self.table_no += 1;
        let head: Vec<Value> = b.get("head").and_then(Value::as_array).cloned().unwrap_or_default();
        let rows: Vec<Vec<Value>> = b
            .get("rows")
            .and_then(Value::as_array)
            .map(|rs| rs.iter().map(|r| r.as_array().cloned().unwrap_or_default()).collect())
            .unwrap_or_default();
        let align = b.get("align").cloned().unwrap_or(Value::Null);
        let n = head.len();
        let full = self.right - self.left;
        let mut natural = vec![0.0f64; n];
        let mut least = vec![0.0f64; n];
        for j in 0..n {
            let cell_head = head.get(j).cloned().unwrap_or(Value::Null);
            let mut maxw = self.runs_w(&cell_head, size, true);
            let mut lw = self.longest_word(&cell_head, size, true);
            for row in &rows {
                if let Some(cell) = row.get(j) {
                    maxw = js_max_list(maxw, self.runs_w(cell, size, false));
                    lw = js_max_list(lw, self.longest_word(cell, size, false));
                }
            }
            natural[j] = maxw + 2.0 * pad;
            least[j] = crate::js::min(natural[j], lw + 2.0 * pad);
        }
        let sum = |a: &[f64]| a.iter().sum::<f64>();
        let mut cols: Vec<f64> = natural.iter().map(|c| c + 0.3).collect();
        if sum(&cols) > full {
            let mut fixed = vec![false; n];
            let mut room = full;
            let mut left = n;
            let mut changed = true;
            while changed && left > 0 {
                changed = false;
                for j in 0..n {
                    if !fixed[j] && cols[j] <= room / left as f64 {
                        fixed[j] = true;
                        room -= cols[j];
                        left -= 1;
                        changed = true;
                    }
                }
            }
            let open: Vec<usize> = (0..n).filter(|j| !fixed[*j]).collect();
            let lo: Vec<f64> = open.iter().map(|j| least[*j] + 0.3).collect();
            let hi: Vec<f64> = open.iter().map(|j| cols[*j]).collect();
            let lo_sum = sum(&lo);
            if lo_sum >= room {
                for (i, j) in open.iter().enumerate() {
                    cols[*j] = js_max_list(lo[i] * room / lo_sum, 1.0);
                }
            } else {
                let extra = room - lo_sum;
                let want = sum(&hi) - lo_sum;
                for (i, j) in open.iter().enumerate() {
                    cols[*j] = lo[i] + if want > 0.0 { extra * (hi[i] - lo[i]) / want } else { 0.0 };
                }
            }
            let t2 = sum(&cols);
            if t2 > full {
                let sc = full / t2;
                for c in cols.iter_mut() {
                    *c *= sc;
                }
            }
        }
        let width = sum(&cols);
        let head_lines = self.row_lines(&head, &cols, size, pad, true);
        let mut head_max = 0usize;
        for cell in &head_lines {
            head_max = head_max.max(cell.len());
        }
        let head_h = head_max as f64 * lh + pad;
        self.y -= 1.0;
        self.ensure(head_h + lh * 2.0);
        self.rule(self.left, self.left + width, self.y, 0.35);
        self.draw_row(&head_lines, true, &cols, width, &align, size, pad, lh);
        for (row_no, r) in rows.iter().enumerate() {
            let ls = self.row_lines(r, &cols, size, pad, false);
            let mut mx = 0usize;
            for cell in &ls {
                mx = mx.max(cell.len());
            }
            let h = mx as f64 * lh + pad;
            if self.y - h < self.bottom {
                self.new_page();
                self.rule(self.left, self.left + width, self.y, 0.35);
                self.draw_row(&head_lines, true, &cols, width, &align, size, pad, lh);
            }
            let top = self.y;
            self.draw_row(&ls, false, &cols, width, &align, size, pad, lh);
            self.rows.push(json!({
                "table": self.table_no,
                "row": row_no,
                "page": self.pages.len().saturating_sub(1),
                "x0": self.left * K,
                "y0": self.y * K,
                "x1": (self.left + width) * K,
                "y1": top * K,
            }));
        }
        self.y -= 3.0;
    }

    fn run(&mut self, blocks: &Value) {
        let arr = blocks.as_array().cloned().unwrap_or_default();
        for b in &arr {
            let t = b.get("t").and_then(Value::as_str).unwrap_or("");
            let runs = b.get("runs").cloned().unwrap_or(Value::Null);
            match t {
                "h" => {
                    let level = b.get("level").and_then(Value::as_f64);
                    let s = match level {
                        Some(l) if l == 1.0 => 7.2,
                        Some(l) if l == 2.0 => 5.6,
                        Some(l) if l == 3.0 => 4.6,
                        Some(l) if l == 4.0 => 4.0,
                        _ => 4.0,
                    };
                    self.ensure(s * 3.2);
                    let f = Flow {
                        size: s,
                        lead: 1.25,
                        x: self.left,
                        width: self.right - self.left,
                        base: json!({ "b": true }),
                        before: if level.map(|l| l <= 2.0).unwrap_or(false) { 3.0 } else { 2.0 },
                        after: if level == Some(1.0) { 3.0 } else { 1.6 },
                        marker: None,
                    };
                    self.flow(&runs, &f);
                    if level == Some(1.0) {
                        self.rule(self.left, self.right, self.y + 1.2, 0.35);
                        self.y -= 1.5;
                    }
                }
                "p" => {
                    let f = Flow {
                        size: 3.6,
                        lead: 1.45,
                        x: self.left,
                        width: self.right - self.left,
                        base: json!({}),
                        before: 0.0,
                        after: 2.2,
                        marker: None,
                    };
                    self.flow(&runs, &f);
                }
                "quote" => {
                    let f = Flow {
                        size: 3.6,
                        lead: 1.45,
                        x: self.left + 6.0,
                        width: self.right - self.left - 6.0,
                        base: json!({ "i": true }),
                        before: 0.0,
                        after: 2.2,
                        marker: None,
                    };
                    self.flow(&runs, &f);
                }
                "ul" | "ol" => {
                    let items = b.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
                    for (i, it) in items.iter().enumerate() {
                        let marker = if t == "ul" { "•".to_string() } else { format!("{}.", i + 1) };
                        let f = Flow {
                            size: 3.6,
                            lead: 1.45,
                            x: self.left + 7.0,
                            width: self.right - self.left - 7.0,
                            base: json!({}),
                            before: 0.0,
                            after: 0.8,
                            marker: Some(marker),
                        };
                        self.flow(it, &f);
                    }
                    self.y -= 1.4;
                }
                "hr" => {
                    self.ensure(4.0);
                    self.y -= 2.0;
                    let y = self.y;
                    self.rule(self.left, self.right, y, 0.25);
                    self.y -= 2.0;
                }
                "table" => self.table_block(b),
                _ => {}
            }
        }
    }

    fn footers(&mut self) {
        let of = self.pages.len();
        for i in 0..of {
            self.cur = i;
            let b = self.bottom;
            self.rule(self.left, self.right, b - 6.0, 0.2);
            if !self.footer.is_empty() {
                let ft = self.footer.clone();
                self.put(&ft, self.left, b - 10.0, 2.6, &json!({}));
            }
            let t = match self.page {
                Some(f) => f(i + 1, of),
                None => format!("{} / {}", i + 1, of),
            };
            let tw = text_width(&t, 2.6, false);
            self.put(&t, self.right - tw, b - 10.0, 2.6, &json!({}));
        }
    }
}

struct LayoutOut {
    pages: Vec<Vec<String>>,
    w: f64,
    h: f64,
    miss: usize,
    rows: Vec<Value>,
    title: String,
    producer: String,
}

fn run_layout<'f, 'p>(
    blocks: &Value,
    opts: &DocOptions<'_>,
    page: Option<&'p dyn Fn(usize, usize) -> String>,
    extras: &mut Vec<FontUse<'f>>,
) -> LayoutOut {
    let (w, h) = match opts.paper {
        "letter" => (215.9, 279.4),
        _ => (210.0, 297.0),
    };
    let producer = if opts.producer.is_empty() { "CadCraft".to_string() } else { opts.producer.to_string() };
    let mut lay = Lay {
        extras,
        page,
        footer: opts.footer.to_string(),
        title: opts.title.to_string(),
        miss: 0,
        pages: Vec::new(),
        cur: 0,
        rows: Vec::new(),
        w,
        h,
        left: 20.0,
        right: w - 20.0,
        top: h - 20.0,
        bottom: 22.0,
        y: 0.0,
        table_no: -1,
    };
    lay.new_page();
    lay.run(blocks);
    lay.footers();
    LayoutOut { pages: lay.pages.clone(), w: lay.w, h: lay.h, miss: lay.miss, rows: lay.rows.clone(), title: lay.title.clone(), producer }
}

fn shape_runs(runs: &Value) -> Value {
    match runs.as_array() {
        Some(arr) => Value::Array(
            arr.iter()
                .map(|r| {
                    let mut o = r.as_object().cloned().unwrap_or_default();
                    let s = s_of(r);
                    let shaped = shape_arabic(&s, &json!({}), None);
                    o.insert("s".into(), Value::String(shaped));
                    Value::Object(o)
                })
                .collect(),
        ),
        None => runs.clone(),
    }
}

fn shape_blocks(blocks: &Value) -> Value {
    let mut out = blocks.as_array().cloned().unwrap_or_default();
    for b in out.iter_mut() {
        let Some(o) = b.as_object_mut() else { continue };
        let t = o.get("t").and_then(Value::as_str).unwrap_or("").to_string();
        if t == "table" {
            if let Some(Value::Array(head)) = o.get("head").cloned() {
                o.insert("head".into(), Value::Array(head.iter().map(shape_runs).collect()));
            }
            if let Some(Value::Array(rows)) = o.get("rows").cloned() {
                let nr = rows
                    .iter()
                    .map(|row| match row {
                        Value::Array(cells) => Value::Array(cells.iter().map(shape_runs).collect()),
                        _ => row.clone(),
                    })
                    .collect();
                o.insert("rows".into(), Value::Array(nr));
            }
        } else if o.get("items").map(|v| truthy(Some(v))).unwrap_or(false) {
            if let Some(Value::Array(items)) = o.get("items").cloned() {
                o.insert("items".into(), Value::Array(items.iter().map(shape_runs).collect()));
            }
        } else if o.get("runs").map(|v| truthy(Some(v))).unwrap_or(false) {
            if let Some(v) = o.get("runs").cloned() {
                o.insert("runs".into(), shape_runs(&v));
            }
        }
    }
    Value::Array(out)
}

/// The bytes JS `Uint8Array.from(s, c => c.charCodeAt(0) & 0xff)` makes.
fn enc_js(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for u in s.encode_utf16() {
        out.push((u & 0xff) as u8);
    }
    out
}

enum Obj {
    Text(String),
    Content(Vec<u8>),
    Extra(PdfParts),
}

fn assemble(
    pages: &[Vec<String>],
    w: f64,
    h: f64,
    title: &str,
    miss: &mut usize,
    producer: &str,
    extra_objects: &[PdfObject],
    extra_fonts: &str,
) -> Vec<u8> {
    let n = pages.len();
    let mut objs: Vec<Obj> = Vec::new();
    objs.push(Obj::Text("<< /Type /Catalog /Pages 2 0 R >>".into()));
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 9 + 2 * i)).collect();
    objs.push(Obj::Text(format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" "))));
    for f in ["Helvetica", "Helvetica-Bold", "Helvetica-Oblique", "Helvetica-BoldOblique", "Courier"] {
        objs.push(Obj::Text(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{f} /Encoding /WinAnsiEncoding >>")));
    }
    let title_lit = lit(title, miss);
    objs.push(Obj::Text(format!("<< /Title {title_lit} /Producer ({producer}) >>")));
    let res = format!(
        "/Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R /F5 7 0 R{} >>",
        if extra_fonts.is_empty() { String::new() } else { format!(" {extra_fonts}") }
    );
    for (i, p) in pages.iter().enumerate() {
        objs.push(Obj::Text(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << {res} >> /Contents {} 0 R >>",
            num(w * K),
            num(h * K),
            10 + 2 * i
        )));
        objs.push(Obj::Content(enc_js(&p.join("\n"))));
    }
    for e in extra_objects {
        objs.push(Obj::Extra(e.parts.clone()));
    }
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n");
    let mut offs: Vec<usize> = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        match o {
            Obj::Text(s) => {
                out.extend_from_slice(&enc_js(&format!("{} 0 obj\n{}\nendobj\n", i + 1, s)));
            }
            Obj::Content(b) => {
                out.extend_from_slice(&enc_js(&format!("{} 0 obj\n<< /Length {} >>\nstream\n", i + 1, b.len())));
                out.extend_from_slice(b);
                out.extend_from_slice(&enc_js("\nendstream\nendobj\n"));
            }
            Obj::Extra(p) => match p {
                PdfParts::Text(s) => {
                    out.extend_from_slice(&enc_js(&format!("{} 0 obj\n{}\nendobj\n", i + 1, s)));
                }
                PdfParts::Stream { head, data, tail } => {
                    out.extend_from_slice(&enc_js(&format!("{} 0 obj\n{}", i + 1, head)));
                    out.extend_from_slice(data);
                    out.extend_from_slice(&enc_js(&format!("{}\nendobj\n", tail)));
                }
            },
        }
    }
    let xref = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1);
    for o in &offs {
        tail.push_str(&format!("{o:010} 00000 n \n"));
    }
    tail.push_str(&format!("trailer\n<< /Size {} /Root 1 0 R /Info 8 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1));
    out.extend_from_slice(&enc_js(&tail));
    out
}

/// `docPdf(blocks, opts)`: the document as PDF 1.4 with the Core 14 fonts.
pub fn doc_pdf(blocks: &Value, opts: &DocOptions) -> DocOutput {
    let mut extras: Vec<FontUse<'static>> = Vec::new();
    let r = run_layout(blocks, opts, opts.page, &mut extras);
    let mut miss = r.miss;
    let bytes = assemble(&r.pages, r.w, r.h, &r.title, &mut miss, &r.producer, &[], "");
    DocOutput { bytes, pages: r.pages.len(), missing: miss, rows: r.rows }
}

/// `docPdfFonts(blocks, { …, fonts })`: characters outside WinAnsi print in the first font that has them,
/// embedded and subset; Arabic is joined and right-to-left text is ordered.
pub fn doc_pdf_fonts(blocks: &Value, opts: &DocOptions, fonts: &[&Ttf]) -> Result<DocOutput, String> {
    if fonts.is_empty() {
        return Ok(doc_pdf(blocks, opts));
    }
    let shaped = shape_blocks(blocks);
    let mut extras: Vec<FontUse> = fonts.iter().map(|f| FontUse::new(f)).collect();
    let r = run_layout(&shaped, opts, opts.page, &mut extras);
    let first = 9 + 2 * r.pages.len();
    let mut objs: Vec<PdfObject> = Vec::new();
    let mut res: Vec<String> = Vec::new();
    let mut n = first;
    for (i, e) in extras.iter_mut().enumerate() {
        if e.order.is_empty() {
            continue;
        }
        let f = font_objects(e, n, None)?;
        res.push(format!("/X{i} {n} 0 R"));
        let count = f.objects.len();
        objs.extend(f.objects);
        n += count;
    }
    let mut miss = r.miss;
    let bytes = assemble(&r.pages, r.w, r.h, &r.title, &mut miss, &r.producer, &objs, &res.join(" "));
    Ok(DocOutput { bytes, pages: r.pages.len(), missing: miss, rows: r.rows })
}
