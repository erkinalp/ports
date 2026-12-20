//! Spool sheets as PDF and CSV (`app/mep/spool-sheet.js`). No DOM, no library: `spool_pdf` writes one page per spool
//! (left, the spool in a 30° isometric view — its centre line, parts, cut numbers on the straight lengths, shop welds as
//! dots, field welds as FW marks, the north arrow; right, the title block and the tables: cut lengths, fittings, welds,
//! bill of materials; the honesty notes under them) and `spool_csv_rows` the rows for `csv_of`.
//!
//! Text is Helvetica in WinAnsiEncoding (characters outside it print as "?" and are counted in `missing`).

/// A centre line of the isometric view: its kind (`pipe` | `bend` | `tee` | `branch` | `valve` | `reducer`), its
/// points (plan mm) and, on a straight pipe length, its cut number.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SheetLine {
    pub kind: String,
    pub pts: Vec<[f64; 3]>,
    pub n: Option<f64>,
}

/// A straight length of the spool: its cut number and length (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SheetCut {
    pub n: f64,
    pub length: f64,
}

/// A fitting (or valve) of the spool: what it is, its angle (bend), its size text, its valve kind, how many and whether
/// it is generic.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SheetFitting {
    pub kind: String,
    pub angle: Option<f64>,
    pub size: String,
    pub valve: Option<String>,
    pub qty: f64,
    pub generic: bool,
}

/// A weld: its mark (`W1` shop, `FW1` field), its kind (`shop` | `field`), where it is (plan mm) and the size.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SheetWeld {
    pub n: String,
    pub kind: String,
    pub at: [f64; 3],
    pub size: String,
}

/// A bill of materials row: `pipe` (by size and schedule, its length summed, its steel weight) or a fitting (by kind and
/// size, its quantity).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SheetBom {
    pub item: String,
    pub size: String,
    pub sch: String,
    pub angle: Option<f64>,
    pub valve: Option<String>,
    pub qty: f64,
    pub kg: Option<f64>,
    pub generic: bool,
}

/// A spool sheet as `spoolSheet` returns it: the spool's identity, its centre lines, its cuts, fittings, welds and bill of
/// materials, and its length along the centre line (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpoolSheet {
    pub id: String,
    pub size_label: String,
    pub sch: String,
    pub system: String,
    pub length: f64,
    pub lines: Vec<SheetLine>,
    pub cuts: Vec<SheetCut>,
    pub fittings: Vec<SheetFitting>,
    pub welds: Vec<SheetWeld>,
    pub bom: Vec<SheetBom>,
}

/// `spoolPdf`'s answer: the PDF bytes and how many characters fell outside WinAnsi.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpoolPdf {
    pub bytes: Vec<u8>,
    pub missing: usize,
}

const PT: f64 = 72.0 / 25.4;
const HW: [u32; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278,
    278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722,
    667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556,
    556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

fn paper_of(name: &str) -> (f64, f64) {
    match name {
        "a4" => (297.0, 210.0),
        "tabloid" => (431.8, 279.4),
        "a3" => (420.0, 297.0),
        _ => (279.4, 215.9),
    }
}

fn win_of(ch: char) -> Option<u32> {
    Some(match ch {
        '²' => 0xb2,
        '³' => 0xb3,
        '°' => 0xb0,
        '×' => 0xd7,
        '—' => 0x97,
        '–' => 0x96,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '…' => 0x85,
        'Ø' => 0xd8,
        'ø' => 0xf8,
        _ => return None,
    })
}

fn text_w(s: &str, size: f64) -> f64 {
    let mut w = 0.0;
    for ch in s.chars() {
        let c = ch as u32;
        w += if (32..=126).contains(&c) { HW[(c - 32) as usize] as f64 } else { 556.0 };
    }
    w / 1000.0 * size
}

/// `num(v)`: `v.toFixed(3)` with trailing zeros (and a bare dot) dropped; a value under 0.00005 in magnitude is 0.
fn num(v: f64) -> String {
    let x = if v.abs() < 5e-5 { 0.0 } else { v };
    let s = format!("{:.3}", x);
    let t = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if t.is_empty() { "0".to_string() } else { t }
}

struct Page {
    ops: Vec<String>,
    missing: usize,
}

impl Page {
    fn new(_w: f64, _h: f64) -> Page {
        Page { ops: Vec::new(), missing: 0 }
    }
    // mm on the sheet, y up from the bottom
    fn width(&mut self, mm: f64) {
        self.ops.push(format!("{} w", num(mm * PT)));
    }
    fn line(&mut self, a: [f64; 2], b: [f64; 2]) {
        self.ops.push(format!("{} {} m {} {} l S", num(a[0] * PT), num(a[1] * PT), num(b[0] * PT), num(b[1] * PT)));
    }
    fn poly(&mut self, pts: &[[f64; 2]]) {
        if pts.len() < 2 {
            return;
        }
        let parts: Vec<String> = pts
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{} {}{}", num(p[0] * PT), num(p[1] * PT), if i > 0 { " l" } else { " m" }))
            .collect();
        self.ops.push(format!("{} S", parts.join(" ")));
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.ops.push(format!("{} {} {} {} re S", num(x * PT), num(y * PT), num(w * PT), num(h * PT)));
    }
    fn dot(&mut self, c: [f64; 2], r: f64, fill: bool) {
        let k = 0.5523 * r;
        let (x, y) = (c[0], c[1]);
        let p = |a: f64, b: f64| format!("{} {}", num(a * PT), num(b * PT));
        self.ops.push(format!(
            "{} m {} {} {} c {} {} {} c {} {} {} c {} {} {} c {}",
            p(x + r, y),
            p(x + r, y + k),
            p(x + k, y + r),
            p(x, y + r),
            p(x - k, y + r),
            p(x - r, y + k),
            p(x - r, y),
            p(x - r, y - k),
            p(x - k, y - r),
            p(x, y - r),
            p(x + k, y - r),
            p(x + r, y - k),
            p(x + r, y),
            if fill { "f" } else { "S" }
        ));
    }
    fn text(&mut self, x: f64, y: f64, s: &str, size: f64, bold: bool, align: &str) {
        let mut out = String::new();
        for ch in s.chars() {
            let mapped = win_of(ch);
            let mut c = mapped.unwrap_or(ch as u32);
            if c > 0xff || c < 0x20 || ((0x7f..0xa0).contains(&c) && mapped.is_none()) {
                c = 0x3f;
                self.missing += 1;
            }
            if c == 0x28 || c == 0x29 || c == 0x5c {
                out.push('\\');
                out.push(char::from_u32(c).unwrap_or('\\'));
            } else if c < 0x7f {
                out.push(char::from_u32(c).unwrap_or('?'));
            } else {
                out.push_str(&format!("\\{:03o}", c));
            }
        }
        let w = text_w(s, size * PT) / PT;
        let x0 = match align {
            "right" => x - w,
            "center" => x - w / 2.0,
            _ => x,
        };
        self.ops.push(format!(
            "BT /{} {} Tf {} {} Td ({}) Tj ET",
            if bold { "F2" } else { "F1" },
            num(size * PT),
            num(x0 * PT),
            num(y * PT),
            out
        ));
    }
}

/// The isometric projection of plan mm (x east, y north, z up).
fn iso(p: [f64; 3]) -> [f64; 2] {
    let c = (std::f64::consts::PI / 6.0).cos();
    let s = (std::f64::consts::PI / 6.0).sin();
    [(p[0] - p[1]) * c, (p[0] + p[1]) * s + p[2]]
}

struct Box {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn draw_iso(pg: &mut Page, sh: &SpoolSheet, bx: &Box, words: &dyn Fn(&str, &[(&str, &str)]) -> String) {
    let all: Vec<[f64; 2]> = sh.lines.iter().flat_map(|l| l.pts.iter().map(|p| iso(*p))).collect();
    if all.is_empty() {
        return;
    }
    let x0 = all.iter().map(|q| q[0]).fold(f64::INFINITY, f64::min);
    let x1 = all.iter().map(|q| q[0]).fold(f64::NEG_INFINITY, f64::max);
    let y0 = all.iter().map(|q| q[1]).fold(f64::INFINITY, f64::min);
    let y1 = all.iter().map(|q| q[1]).fold(f64::NEG_INFINITY, f64::max);
    let pad = 14.0;
    let s = f64::min((bx.w - 2.0 * pad) / f64::max(1.0, x1 - x0), (bx.h - 2.0 * pad) / f64::max(1.0, y1 - y0));
    let cx = bx.x + bx.w / 2.0 - (x0 + x1) / 2.0 * s;
    let cy = bx.y + bx.h / 2.0 - (y0 + y1) / 2.0 * s;
    let p2 = |p: [f64; 3]| -> [f64; 2] {
        let q = iso(p);
        [cx + q[0] * s, cy + q[1] * s]
    };
    for l in &sh.lines {
        pg.width(if l.kind == "pipe" { 0.7 } else { 0.5 });
        pg.poly(&l.pts.iter().map(|p| p2(*p)).collect::<Vec<_>>());
        if l.kind == "pipe"
            && let Some(n) = l.n
            && n != 0.0
            && l.pts.len() >= 2
        {
            let a = p2(l.pts[0]);
            let b = p2(l.pts[1]);
            let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            pg.dot([m[0], m[1] + 3.2], 2.4, false);
            pg.text(m[0], m[1] + 2.3, &crate::js::num_str(n), 2.4, false, "center");
        }
        if l.kind == "valve" && l.pts.len() >= 2 {
            let a = p2(l.pts[0]);
            let b = p2(l.pts[1]);
            pg.width(0.35);
            pg.line([a[0], a[1] - 1.5], [b[0], b[1] + 1.5]);
            pg.line([a[0], a[1] + 1.5], [b[0], b[1] - 1.5]);
        }
    }
    pg.width(0.3);
    for wd in &sh.welds {
        let q = p2(wd.at);
        if wd.kind == "shop" {
            pg.dot(q, 0.9, true);
        } else {
            pg.dot(q, 1.5, false);
            pg.text(q[0] + 2.0, q[1] - 3.5, &wd.n, 2.2, true, "left");
        }
    }
    // the plan's north: an arrow along +y in the iso view
    let o = [bx.x + 10.0, bx.y + 12.0];
    let n = iso([0.0, 1.0, 0.0]);
    let nl = n[0].hypot(n[1]);
    pg.width(0.35);
    pg.line(o, [o[0] + n[0] / nl * 8.0, o[1] + n[1] / nl * 8.0]);
    pg.text(o[0] + n[0] / nl * 9.5, o[1] + n[1] / nl * 9.5, &words("mep.sp.north", &[]), 2.4, false, "left");
    pg.rect(bx.x, bx.y, bx.w, bx.h);
}

fn col_w(w: f64, cols: &[char], i: usize) -> f64 {
    let weights: Vec<f64> = cols.iter().map(|c| if *c == 'w' { 3.0 } else { 1.0 }).collect();
    let total: f64 = weights.iter().sum();
    w * weights[i] / total
}

/// A small table: rows of cells under a heading; → the y it ended at.
#[allow(clippy::too_many_arguments)]
fn table(pg: &mut Page, x: f64, y: f64, w: f64, title: &str, head: &[String], rows: &[Vec<String>], cols: &[char]) -> f64 {
    let mut y = y;
    pg.text(x, y, title, 3.0, true, "left");
    y -= 4.6;
    let step = 3.9;
    let mut cx = x;
    for (i, h) in head.iter().enumerate() {
        let cw = col_w(w, cols, i);
        if cols[i] == 'r' {
            pg.text(cx + cw - 1.0, y, h, 2.4, true, "right");
        } else {
            pg.text(cx, y, h, 2.4, true, "left");
        }
        cx += cw;
    }
    pg.width(0.2);
    pg.line([x, y - 1.2], [x + w, y - 1.2]);
    for r in rows {
        y -= step;
        cx = x;
        for (i, c) in r.iter().enumerate() {
            let cw = col_w(w, cols, i);
            if cols[i] == 'r' {
                pg.text(cx + cw - 1.0, y, c, 2.4, false, "right");
            } else {
                pg.text(cx, y, c, 2.4, false, "left");
            }
            cx += cw;
        }
    }
    y - 6.0
}

fn fit_text(kind: &str, angle: Option<f64>, valve: Option<&str>, generic: bool, words: &dyn Fn(&str, &[(&str, &str)]) -> String) -> String {
    let mut t = if kind == "bend" {
        let a = crate::js::num_str(angle.unwrap_or(f64::NAN));
        words("mep.sp.fit.bend", &[("a", &a)])
    } else if kind == "valve" {
        let v = valve.unwrap_or("");
        words(&format!("mep.valve.{v}"), &[])
    } else {
        words(&format!("mep.fit.{kind}"), &[])
    };
    if generic {
        t.push(' ');
        t.push_str(&words("mep.sp.generic", &[]));
    }
    t
}

fn wrap(s: &str, w: f64, size: f64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let t = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if text_w(&t, size * PT) / PT > w && !cur.is_empty() {
            out.push(cur);
            cur = word.to_string();
        } else {
            cur = t;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn assemble(pages: &[Page], w: f64, h: f64, title: &str) -> Vec<u8> {
    let mut objs: Vec<String> = Vec::new();
    let add = |objs: &mut Vec<String>, s: String| -> usize {
        objs.push(s);
        objs.len()
    };
    let catalog = add(&mut objs, String::new());
    let tree = add(&mut objs, String::new());
    let f1 = add(&mut objs, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string());
    let f2 = add(&mut objs, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_string());
    let mut kids: Vec<usize> = Vec::new();
    for pg in pages {
        let body = pg.ops.join("\n");
        let content = add(&mut objs, format!("<< /Length {} >>\nstream\n{}\nendstream", body.len(), body));
        kids.push(add(
            &mut objs,
            format!(
                "<< /Type /Page /Parent {} 0 R /MediaBox [0 0 {} {}] /Contents {} 0 R /Resources << /Font << /F1 {} 0 R /F2 {} 0 R >> >> >>",
                tree,
                num(w * PT),
                num(h * PT),
                content,
                f1,
                f2
            ),
        ));
    }
    objs[catalog - 1] = format!("<< /Type /Catalog /Pages {tree} 0 R >>");
    objs[tree - 1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.iter().map(|k| format!("{k} 0 R")).collect::<Vec<_>>().join(" "),
        kids.len()
    );
    let clean: String = title
        .chars()
        .filter(|c| !matches!(c, '(' | ')' | '\\'))
        .map(|c| if (' '..='~').contains(&c) { c } else { '?' })
        .take(200)
        .collect();
    let info = add(&mut objs, format!("<< /Producer (CadCraft BimCraft) /Title ({clean}) >>"));
    let mut out = "%PDF-1.4\n".to_string();
    let mut offs: Vec<usize> = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.push_str(&format!("{} 0 obj\n{}\nendobj\n", i + 1, o));
    }
    let xref = out.len();
    out.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1));
    for o in &offs {
        out.push_str(&format!("{:010} 00000 n \n", o));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root {} 0 R /Info {} 0 R >>\nstartxref\n{}\n%%EOF\n",
        objs.len() + 1,
        catalog,
        info,
        xref
    ));
    out.chars().map(|c| (c as u32 & 0xff) as u8).collect()
}

/// `spoolPdf(sheets, { L, words, paper, project, date })`: one page per spool sheet. `l(mm)` is a length in the drawing's
/// units, `words(key, fills)` the words in the person's language (the app's `t`).
pub fn spool_pdf(
    sheets: &[SpoolSheet],
    l: &dyn Fn(f64) -> String,
    words: &dyn Fn(&str, &[(&str, &str)]) -> String,
    paper: &str,
    project: &str,
    date: &str,
) -> SpoolPdf {
    let (w, h) = paper_of(paper);
    let mut pages: Vec<Page> = Vec::new();
    let mut missing = 0usize;
    for sh in sheets {
        let mut pg = Page::new(w, h);
        let m = 10.0;
        let split = w * 0.58;
        pg.width(0.5);
        pg.rect(m, m, w - 2.0 * m, h - 2.0 * m);
        draw_iso(&mut pg, sh, &Box { x: m + 3.0, y: m + 3.0, w: split - m - 6.0, h: h - 2.0 * m - 6.0 }, words);
        // the title block
        let x = split + 2.0;
        let tw = w - m - 3.0 - x;
        let mut y = h - m - 8.0;
        pg.text(x, y, &words("mep.sp.sheet.title", &[("id", &sh.id)]), 5.0, true, "left");
        y -= 6.5;
        let sys = words(&format!("mep.sys.{}", sh.system), &[]);
        let len_s = l(sh.length);
        let lines = [
            words("mep.sp.sheet.run", &[("size", &sh.size_label), ("sch", &sh.sch), ("sys", &sys)]),
            words("mep.sp.sheet.len", &[("len", &len_s)]),
            project.to_string(),
            date.to_string(),
        ];
        for line in lines.iter().filter(|s| !s.is_empty()) {
            pg.text(x, y, line, 2.8, false, "left");
            y -= 4.2;
        }
        y -= 2.0;
        let sch_w = words("mep.sp.sch", &[("s", &sh.sch)]);
        y = table(
            &mut pg,
            x,
            y,
            tw,
            &words("mep.sp.cuts", &[]),
            &[words("mep.sp.c.n", &[]), words("mep.sp.c.size", &[]), words("mep.sp.c.len", &[])],
            &sh.cuts.iter().map(|c| vec![crate::js::num_str(c.n), format!("{} {sch_w}", sh.size_label), l(c.length)]).collect::<Vec<_>>(),
            &['l', 'w', 'r'],
        );
        y = table(
            &mut pg,
            x,
            y,
            tw,
            &words("mep.sp.fittings", &[]),
            &[words("mep.sp.c.qty", &[]), words("mep.sp.c.what", &[]), words("mep.sp.c.size", &[])],
            &sh.fittings
                .iter()
                .map(|f| vec![crate::js::num_str(f.qty), fit_text(&f.kind, f.angle, f.valve.as_deref(), f.generic, words), f.size.clone()])
                .collect::<Vec<_>>(),
            &['l', 'w', 'r'],
        );
        y = table(
            &mut pg,
            x,
            y,
            tw,
            &words("mep.sp.welds", &[]),
            &[words("mep.sp.c.n", &[]), words("mep.sp.c.kind", &[]), words("mep.sp.c.size", &[])],
            &sh.welds
                .iter()
                .map(|wd| vec![wd.n.clone(), words(&format!("mep.sp.weld.{}", wd.kind), &[]), wd.size.clone()])
                .collect::<Vec<_>>(),
            &['l', 'w', 'r'],
        );
        y = table(
            &mut pg,
            x,
            y,
            tw,
            &words("mep.sp.bom", &[]),
            &[words("mep.sp.c.qty", &[]), words("mep.sp.c.what", &[]), words("mep.sp.c.kg", &[])],
            &sh.bom
                .iter()
                .map(|b| {
                    let is_pipe = b.item == "pipe";
                    let qty = if is_pipe { l(b.qty) } else { crate::js::num_str(b.qty) };
                    let what = if is_pipe {
                        words("mep.sp.bom.pipe", &[("size", &b.size), ("sch", &b.sch)])
                    } else {
                        format!("{} {}", fit_text(&b.item, b.angle, b.valve.as_deref(), b.generic, words), b.size)
                    };
                    let kg = match b.kg {
                        None => "—".to_string(),
                        Some(k) => format!("{} kg", crate::js::num_str(crate::js::round(k * 10.0) / 10.0)),
                    };
                    vec![qty, what, kg]
                })
                .collect::<Vec<_>>(),
            &['l', 'w', 'r'],
        );
        for note in [words("mep.sp.note.cut", &[]), words("mep.sp.note.generic", &[]), words("mep.sp.note.aid", &[])] {
            if y < m + 6.0 {
                break;
            }
            for part in wrap(&note, tw, 2.3) {
                pg.text(x, y, &part, 2.3, false, "left");
                y -= 3.3;
            }
            y -= 1.0;
        }
        missing += pg.missing;
        pages.push(pg);
    }
    let title = sheets.iter().map(|s| s.id.clone()).collect::<Vec<_>>().join(", ");
    SpoolPdf { bytes: assemble(&pages, w, h, &title), missing }
}

/// `spoolCsvRows(sheets, { L, words })`: a block per spool (its id and list, then its cuts, fittings, welds and bill of
/// materials) under the header row, for `csv_of`.
pub fn spool_csv_rows(
    sheets: &[SpoolSheet],
    l: &dyn Fn(f64) -> String,
    words: &dyn Fn(&str, &[(&str, &str)]) -> String,
) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = vec![vec![
        words("mep.sp.c.spool", &[]),
        words("mep.sp.c.section", &[]),
        words("mep.sp.c.n", &[]),
        words("mep.sp.c.what", &[]),
        words("mep.sp.c.size", &[]),
        words("mep.sp.c.qty", &[]),
        words("mep.sp.c.len", &[]),
        words("mep.sp.c.kg", &[]),
    ]];
    for sh in sheets {
        for c in &sh.cuts {
            rows.push(vec![
                sh.id.clone(),
                words("mep.sp.cuts", &[]),
                crate::js::num_str(c.n),
                words("mep.sp.bom.pipe", &[("size", &sh.size_label), ("sch", &sh.sch)]),
                sh.size_label.clone(),
                "1".into(),
                l(c.length),
                String::new(),
            ]);
        }
        for f in &sh.fittings {
            rows.push(vec![
                sh.id.clone(),
                words("mep.sp.fittings", &[]),
                String::new(),
                fit_text(&f.kind, f.angle, f.valve.as_deref(), f.generic, words),
                f.size.clone(),
                crate::js::num_str(f.qty),
                String::new(),
                String::new(),
            ]);
        }
        for wd in &sh.welds {
            rows.push(vec![
                sh.id.clone(),
                words("mep.sp.welds", &[]),
                wd.n.clone(),
                words(&format!("mep.sp.weld.{}", wd.kind), &[]),
                wd.size.clone(),
                "1".into(),
                String::new(),
                String::new(),
            ]);
        }
        for b in &sh.bom {
            let is_pipe = b.item == "pipe";
            let what = if is_pipe {
                words("mep.sp.bom.pipe", &[("size", &b.size), ("sch", &b.sch)])
            } else {
                fit_text(&b.item, b.angle, b.valve.as_deref(), b.generic, words)
            };
            rows.push(vec![
                sh.id.clone(),
                words("mep.sp.bom", &[]),
                String::new(),
                what,
                b.size.clone(),
                if is_pipe { String::new() } else { crate::js::num_str(b.qty) },
                if is_pipe { l(b.qty) } else { String::new() },
                match b.kg {
                    None => String::new(),
                    Some(k) => crate::js::num_str(crate::js::round(k * 100.0) / 100.0),
                },
            ]);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn echo_words(k: &str, fills: &[(&str, &str)]) -> String {
        if fills.is_empty() {
            k.to_string()
        } else {
            format!("{k}[{}]", fills.iter().map(|(a, b)| format!("{a}={b}")).collect::<Vec<_>>().join(","))
        }
    }

    fn sheet(id: &str) -> SpoolSheet {
        SpoolSheet {
            id: id.to_string(),
            size_label: "3/4\"".into(),
            sch: "40".into(),
            system: "cw".into(),
            length: 2500.0,
            lines: vec![
                SheetLine { kind: "pipe".into(), pts: vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]], n: Some(1.0) },
                SheetLine { kind: "valve".into(), pts: vec![[1000.0, 0.0, 0.0], [1200.0, 0.0, 0.0]], n: None },
                SheetLine { kind: "pipe".into(), pts: vec![[1200.0, 0.0, 0.0], [2500.0, 0.0, 0.0]], n: Some(2.0) },
            ],
            cuts: vec![SheetCut { n: 1.0, length: 1000.0 }, SheetCut { n: 2.0, length: 1300.0 }],
            fittings: vec![
                SheetFitting {
                    kind: "valve".into(),
                    angle: None,
                    size: "3/4\"".into(),
                    valve: Some("gate".into()),
                    qty: 1.0,
                    generic: true,
                },
                SheetFitting { kind: "bend".into(), angle: Some(90.0), size: "3/4\"".into(), valve: None, qty: 2.0, generic: false },
            ],
            welds: vec![
                SheetWeld { n: "W1".into(), kind: "shop".into(), at: [1000.0, 0.0, 0.0], size: "3/4\"".into() },
                SheetWeld { n: "FW1".into(), kind: "field".into(), at: [2500.0, 0.0, 0.0], size: "3/4\"".into() },
            ],
            bom: vec![
                SheetBom {
                    item: "pipe".into(),
                    size: "3/4\"".into(),
                    sch: "40".into(),
                    angle: None,
                    valve: None,
                    qty: 2300.0,
                    kg: Some(3.25),
                    generic: true,
                },
                SheetBom {
                    item: "valve".into(),
                    size: "3/4\"".into(),
                    sch: String::new(),
                    angle: None,
                    valve: Some("gate".into()),
                    qty: 1.0,
                    kg: None,
                    generic: true,
                },
                SheetBom {
                    item: "bend".into(),
                    size: "3/4\"".into(),
                    sch: String::new(),
                    angle: Some(90.0),
                    valve: None,
                    qty: 2.0,
                    kg: None,
                    generic: false,
                },
            ],
        }
    }

    #[test]
    fn spool_pdf_and_csv_rows_as_the_js() {
        let l = |mm: f64| format!("{} mm", crate::js::num_str(crate::js::round(mm)));
        let l_csv = |mm: f64| crate::js::num_str(crate::js::round(mm));
        let s = sheet("CW-L01-S01");
        let out = spool_pdf(std::slice::from_ref(&s), &l, &echo_words, "letter", "Project X", "2026-12-20");
        assert_eq!(out.missing, 0);
        let text = String::from_utf8(out.bytes.clone()).unwrap();
        assert!(text.starts_with("%PDF-1.4\n"), "{}", &text[..40]);
        assert!(text.ends_with("%%EOF\n"));
        assert!(text.contains("xref\n0 "));
        assert!(text.contains("startxref"));
        // letter, one page, Helvetica in WinAnsi
        assert!(text.contains("/MediaBox [0 0 792 612]"), "{}", text.lines().take(12).collect::<Vec<_>>().join("|"));
        assert!(text.contains("/Count 1"));
        assert!(text.contains("/BaseFont /Helvetica /Encoding /WinAnsiEncoding"));
        assert!(text.contains("/BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding"));
        assert!(text.contains("/Producer (CadCraft BimCraft) /Title (CW-L01-S01)"));
        // the title block, the tables and the notes are written as text
        assert!(text.contains("(mep.sp.sheet.title[id=CW-L01-S01]) Tj ET"));
        assert!(text.contains("(mep.sp.sheet.run[size=3/4\",sch=40,sys=mep.sys.cw]) Tj ET"));
        assert!(text.contains("(mep.sp.sheet.len[len=2500 mm]) Tj ET"));
        assert!(text.contains("(Project X) Tj ET"));
        assert!(text.contains("(mep.sp.cuts) Tj ET"));
        assert!(text.contains("(3/4\" mep.sp.sch[s=40]) Tj ET")); // the size and schedule drawn as one cell
        assert!(text.contains("(mep.sp.fit.bend[a=90]) Tj ET"));
        assert!(text.contains("(mep.valve.gate mep.sp.generic) Tj ET"));
        assert!(text.contains("(mep.sp.bom.pipe[size=3/4\",sch=40]) Tj ET"));
        assert!(text.contains("(3.3 kg) Tj ET"));
        assert!(text.contains("(mep.sp.note.cut) Tj ET"));
        // the em dash of a fitting with no weight is WinAnsi 0x97, written as an octal escape
        assert!(text.contains("(\\227) Tj ET"));
        // the drawing: lines, the valve's cross, the welds' dots and FW marks, the cut numbers and the north arrow
        assert!(text.contains("1.984 w"), "0.7 mm of line width in points");
        assert!(text.contains("0.992 w"), "0.35 mm of line width in points");
        assert!(text.contains("BT /F2 "), "a bold text object (the field weld mark)");
        assert!(text.contains("(1) Tj ET") && text.contains("(2) Tj ET"));
        assert!(text.contains("(FW1) Tj ET"));
        assert!(text.contains("(mep.sp.north) Tj ET"));
        // A4 paper
        let a4 = spool_pdf(std::slice::from_ref(&s), &l, &echo_words, "a4", "", "");
        let t4 = String::from_utf8(a4.bytes).unwrap();
        assert!(t4.contains("/MediaBox [0 0 841.89 595.276]"), "{}", t4.lines().take(8).collect::<Vec<_>>().join("|"));
        // a character outside WinAnsi prints as "?" and is counted
        let bad = sheet("spool-漢");
        let ob = spool_pdf(std::slice::from_ref(&bad), &l, &echo_words, "letter", "", "");
        assert_eq!(ob.missing, 1);
        let tb = String::from_utf8(ob.bytes).unwrap();
        assert!(tb.contains("(mep.sp.sheet.title[id=spool-?]) Tj ET"));
        // WinAnsi-mapped marks (Ø, ×, °) do not count as missing
        let mut ok = sheet("S2");
        ok.size_label = "Ø25".into();
        ok.fittings[1].size = "400×200".into();
        let oo = spool_pdf(std::slice::from_ref(&ok), &l, &echo_words, "letter", "", "");
        assert_eq!(oo.missing, 0);
        let to = String::from_utf8(oo.bytes).unwrap();
        assert!(to.contains("(\\33025 mep.sp.sch[s=40]) Tj ET"), "the Ø is WinAnsi 0xd8 as an octal escape");
        assert!(to.contains("(400\\327200) Tj ET"), "the × is WinAnsi 0xd7 as an octal escape");

        // CSV rows: header + per spool the cuts, fittings, welds and bill of materials
        let rows = spool_csv_rows(std::slice::from_ref(&s), &l_csv, &echo_words);
        assert_eq!(
            rows[0],
            vec![
                "mep.sp.c.spool",
                "mep.sp.c.section",
                "mep.sp.c.n",
                "mep.sp.c.what",
                "mep.sp.c.size",
                "mep.sp.c.qty",
                "mep.sp.c.len",
                "mep.sp.c.kg"
            ]
        );
        assert_eq!(rows.len(), 1 + 2 + 2 + 2 + 3);
        assert_eq!(
            rows[1],
            vec![
                "CW-L01-S01".to_string(),
                "mep.sp.cuts".into(),
                "1".into(),
                "mep.sp.bom.pipe[size=3/4\",sch=40]".into(),
                "3/4\"".into(),
                "1".into(),
                "1000".into(),
                String::new()
            ]
        );
        assert_eq!(
            rows[3],
            vec![
                "CW-L01-S01".to_string(),
                "mep.sp.fittings".into(),
                String::new(),
                "mep.valve.gate mep.sp.generic".into(),
                "3/4\"".into(),
                "1".into(),
                String::new(),
                String::new()
            ]
        );
        assert_eq!(rows[4][3], "mep.sp.fit.bend[a=90]");
        assert_eq!(rows[5][2], "W1");
        assert_eq!(rows[5][3], "mep.sp.weld.shop");
        assert_eq!(rows[7][6], "2300");
        assert_eq!(rows[7][7], "3.25");
        assert_eq!(rows[8][5], "1");
        assert_eq!(rows[8][6], "");
        assert_eq!(rows[8][7], "");
        let csv = crate::mep_spools::csv_of(&rows);
        assert!(csv.starts_with("mep.sp.c.spool,mep.sp.c.section,") && csv.ends_with("\r\n"));
        // the real catalog answers these words (the app's t)
        let t = |k: &str, fills: &[(&str, &str)]| crate::draw::tr::t(k, fills);
        let real = spool_pdf(std::slice::from_ref(&s), &l, &t, "letter", "Project X", "2026-12-20");
        let tr_text = String::from_utf8(real.bytes).unwrap();
        assert!(tr_text.contains("(Spool CW-L01-S01) Tj ET"));
        assert!(tr_text.contains("(Elbow 90\\260, long radius) Tj ET"), "the degree sign is WinAnsi 0xb0");
    }
}
