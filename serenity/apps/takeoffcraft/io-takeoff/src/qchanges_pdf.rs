//! `qchanges.js` `changesPdf` — the quantity-change report as a PDF (Letter, landscape): a title and the two
//! revisions, the head row, one line per shown change (name, status, unit, before, now, difference, percent, money),
//! page breaks with the head row repeated, the foot rows (net change, per-unit changes, counts, the two totals) and
//! `Page {n}` at the foot of every page. The layout, the truncation with `…`, the WinAnsi mapping and the metadata are
//! qchanges.js's; the pages are written with pdf-lib's text and line operators.

use serde_json::Value;

use cc_takeoff::jv;
use cc_takeoff::qchanges::table;

use crate::pdfmarks::{Canvas, Font, Rgb};
use crate::pdfw::{PO, Writer};
use crate::stdfont;

const PW: f64 = 792.0;
const PH: f64 = 612.0;
const M: f64 = 40.0;
const INK: Rgb = (0.1, 0.1, 0.12);
const GREY: Rgb = (0.4, 0.4, 0.44);
const RULE: Rgb = (0.75, 0.75, 0.78);

/// `winAnsi(x)` of qchanges.js: the characters WinAnsi can draw (and `\n`) survive, everything else becomes `?`
/// (one per UTF-16 unit, as the JS regular expression replaces them).
fn win_ansi(s: &str) -> String {
    let mut out = String::new();
    for u in s.encode_utf16() {
        match char::from_u32(u32::from(u)) {
            Some('\n') => out.push('\n'),
            Some(c) if stdfont::winansi(c).is_some() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

/// `fill(text, { n })`: `{n}` is the page number, any other `{name}` is empty.
fn fill_page(text: &str, n: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars.get(i) == Some(&'{') {
            let mut j = i.saturating_add(1);
            let mut name = String::new();
            while let Some(c) = chars.get(j) {
                if *c == '}' {
                    break;
                }
                if c.is_ascii_alphanumeric() || *c == '_' {
                    name.push(*c);
                    j = j.saturating_add(1);
                } else {
                    name.clear();
                    break;
                }
            }
            if !name.is_empty() && chars.get(j) == Some(&'}') {
                if name == "n" {
                    out.push_str(&n.to_string());
                }
                i = j.saturating_add(1);
                continue;
            }
        }
        if let Some(c) = chars.get(i) {
            out.push(*c);
        }
        i = i.saturating_add(1);
    }
    out
}

/// `cut(txt, f, size, w)`: the WinAnsi text if it fits, else shortened until it plus `…` fits (at least one character).
fn cut(txt: &str, f: Font, size: f64, w: f64) -> String {
    let x = win_ansi(txt);
    if f.width(&x, size) <= w {
        return x;
    }
    let mut chars: Vec<char> = x.chars().collect();
    let mut guard = 0usize;
    while chars.len() > 1 && guard < 10_000 {
        guard = guard.saturating_add(1);
        let mut probe = chars.iter().collect::<String>();
        probe.push('…');
        if f.width(&probe, size) <= w {
            break;
        }
        chars.pop();
    }
    let mut out: String = chars.into_iter().collect();
    out.push('…');
    out
}

struct Col {
    x: f64,
    w: f64,
    right: bool,
}

/// The eight columns of qchanges.js's table.
fn cols() -> [Col; 8] {
    [
        Col { x: M, w: 250.0, right: false },
        Col { x: M + 255.0, w: 56.0, right: false },
        Col { x: M + 315.0, w: 38.0, right: false },
        Col { x: M + 360.0, w: 70.0, right: true },
        Col { x: M + 435.0, w: 70.0, right: true },
        Col { x: M + 510.0, w: 70.0, right: true },
        Col { x: M + 585.0, w: 50.0, right: true },
        Col { x: M + 640.0, w: 72.0, right: true },
    ]
}

struct Doc {
    pages: Vec<Canvas>,
    y: f64,
}

impl Doc {
    fn new() -> Doc {
        Doc { pages: vec![Canvas::new()], y: PH - M }
    }

    fn text_at(&mut self, s: &str, x: f64, size: f64, font: Font, color: Rgb) {
        let y = self.y;
        if let Some(p) = self.pages.last_mut() {
            p.text(s, x, y, size, font, color, 0.0);
        }
    }

    /// `cell(txt, c, size, f, color)`.
    fn cell(&mut self, txt: &Value, c: &Col, size: f64, f: Font, color: Rgb) {
        let s = cut(&jv::to_string(Some(txt)), f, size, c.w);
        let w = f.width(&s, size);
        let x = if c.right { c.x + c.w - w } else { c.x };
        let y = self.y;
        if let Some(p) = self.pages.last_mut() {
            p.text(&s, x, y, size, f, color, 0.0);
        }
    }

    /// pdf-lib's `drawLine({ start, end, thickness, color })`.
    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, thickness: f64, color: Rgb) {
        if let Some(p) = self.pages.last_mut() {
            let c = &mut p.c;
            c.op("q", &[]);
            c.op("RG", &[color.0, color.1, color.2]);
            c.op("w", &[thickness]);
            c.dash(&[], 0.0);
            c.op("m", &[x0, y0]);
            c.op("m", &[x0, y0]);
            c.op("l", &[x1, y1]);
            c.op("S", &[]);
            c.op("Q", &[]);
        }
    }

    /// `foot()`: `{n}` in `W.page` (default `Page {n}`), right of the page's bottom-left, at `x = PW - M - 40`.
    fn foot(&mut self, w: &std::collections::HashMap<String, String>) {
        let word = w.get("page").filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| "Page {n}".to_string());
        let s = win_ansi(&fill_page(&word, self.pages.len()));
        let x = PW - M - 40.0;
        let y = M - 22.0;
        if let Some(p) = self.pages.last_mut() {
            p.text(&s, x, y, 8.0, Font::Regular, GREY, 0.0);
        }
    }

    /// `headRow()`: the head words in grey bold, a rule under them, then a smaller line advance.
    fn head_row(&mut self, head: &[Value]) {
        let cs = cols();
        for (i, h) in head.iter().enumerate() {
            if let Some(c) = cs.get(i) {
                self.cell(h, c, 8.5, Font::Bold, GREY);
            }
        }
        let y = self.y - 4.0;
        self.line(M, y, PW - M, y, 0.6, RULE);
        self.y -= 15.0;
    }

    /// `need(h)`: a new page with the repeated head row when the next `h` points do not fit above the foot margin.
    fn need(&mut self, h: f64, w: &std::collections::HashMap<String, String>, head: &[Value]) {
        if self.y - h < M + 10.0 {
            self.foot(w);
            self.pages.push(Canvas::new());
            self.y = PH - M;
            self.head_row(head);
        }
    }
}

fn empty_str(v: &Value) -> bool {
    matches!(v, Value::String(s) if s.is_empty())
}

/// `changesPdf(PDFLib, d, info)` → the PDF bytes (Letter, landscape).
pub fn changes_pdf(d: &Value, info: &Value) -> Vec<u8> {
    let t = table(d, info);
    let w = &t.w;
    let title = w.get("title").map_or_else(|| "Quantity changes".to_string(), Clone::clone);
    let info_title = if jv::truthy(info.get("title")) { jv::to_string(info.get("title")) } else { String::new() };
    let cs = cols();
    let mut doc = Doc::new();
    // the title
    doc.text_at(&win_ansi(&title), M, 20.0, Font::Bold, INK);
    doc.y -= 24.0;
    // the revisions and the date worked out (T.top's first row is the title, drawn separately)
    for row in t.top.iter().skip(1) {
        let k = row.first().map_or_else(String::new, |v| jv::to_string(Some(v)));
        let v = row.get(1).map_or_else(String::new, |v| jv::to_string(Some(v)));
        doc.text_at(&win_ansi(&k), M, 9.5, Font::Bold, GREY);
        let s = cut(&v, Font::Regular, 9.5, PW - 2.0 * M - 60.0);
        doc.text_at(&s, M + 60.0, 9.5, Font::Regular, INK);
        doc.y -= 13.0;
    }
    if !info_title.is_empty() {
        doc.text_at(&win_ansi(&info_title), M, 9.5, Font::Regular, GREY);
        doc.y -= 13.0;
    }
    doc.y -= 8.0;
    doc.head_row(&t.head);
    // the body: one line per shown change
    let shown = d.get("shown").and_then(Value::as_array).cloned().unwrap_or_default();
    for (i, _r) in shown.iter().enumerate() {
        doc.need(13.0, w, &t.head);
        if let Some(row) = t.body.get(i) {
            for (k, v) in row.iter().enumerate() {
                if let Some(c) = cs.get(k) {
                    doc.cell(v, c, 8.5, Font::Regular, INK);
                }
            }
        }
        doc.y -= 12.5;
    }
    // the rule above the foot
    doc.y -= 4.0;
    doc.need(40.0, w, &t.head);
    let ry = doc.y + 8.0;
    doc.line(M, ry, PW - M, ry, 0.8, INK);
    // the foot rows: net money, the per-unit nets, counts, the two estimate totals
    for f in &t.foot {
        doc.need(14.0, w, &t.head);
        if let Some(c) = cs.first()
            && let Some(v) = f.first()
        {
            doc.cell(v, c, 9.0, Font::Bold, INK);
        }
        if let Some(v) = f.get(1).filter(|v| jv::truthy(Some(v)))
            && let Some(c) = cs.get(1)
        {
            let wide = Col { x: c.x, w: 260.0, right: false };
            doc.cell(v, &wide, 9.0, Font::Regular, INK);
        }
        if let Some(v) = f.get(5).filter(|v| !empty_str(v))
            && let Some(c) = cs.get(5)
        {
            doc.cell(v, c, 9.0, Font::Bold, INK);
        }
        if let Some(v) = f.get(7).filter(|v| !empty_str(v))
            && let Some(c) = cs.get(7)
        {
            doc.cell(v, c, 9.0, Font::Bold, INK);
        }
        doc.y -= 13.0;
    }
    doc.foot(w);

    // the document: catalog, page tree, pages, fonts, Info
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
    let mut kids = Vec::new();
    for cv in &doc.pages {
        let content = writer.add_stream(vec![], &cv.c.bytes);
        let fonts: Vec<(String, PO)> =
            cv.fonts.iter().map(|(f, n)| (n.clone(), if *f == Font::Regular { helv.clone() } else { helv_b.clone() })).collect();
        let page = PO::dict(vec![
            ("Type", PO::name("Page")),
            ("Parent", PO::Ref(pages_n, 0)),
            ("MediaBox", PO::Arr(vec![PO::Num(0.0), PO::Num(0.0), PO::Num(PW), PO::Num(PH)])),
            ("Resources", PO::dict(vec![("Font", PO::Dict(fonts)), ("ExtGState", PO::Dict(cv.ext_g_states.clone()))])),
            ("Contents", PO::Arr(vec![content])),
        ]);
        kids.push(writer.add(&page));
    }
    let count = kids.len() as f64;
    let mut pages_body = Vec::new();
    crate::pdfw::write(&mut pages_body, &PO::dict(vec![("Type", PO::name("Pages")), ("Kids", PO::Arr(kids)), ("Count", PO::Num(count))]));
    writer.put(pages_n, 0, pages_body);
    let catalog = writer.add(&PO::dict(vec![("Type", PO::name("Catalog")), ("Pages", PO::Ref(pages_n, 0))]));
    let title_meta = win_ansi(&format!("{title}{}", if info_title.is_empty() { String::new() } else { format!(": {info_title}") }));
    let info_ref = writer.add(&PO::dict(vec![
        ("Producer", PO::Str(b"TakeoffCraft (pdf-lib)".to_vec())),
        ("Creator", PO::Str(b"TakeoffCraft".to_vec())),
        ("Title", PO::Str(title_meta.chars().filter_map(stdfont::winansi).collect())),
    ]));
    writer.finish(&[], vec![("Root", catalog), ("Info", info_ref)])
}
