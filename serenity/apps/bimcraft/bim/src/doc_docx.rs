//! report/md-blocks.js + doc-docx.js — a document's Markdown as blocks (the parser shared by the document renderer)
//! and the document's blocks as a Word document, `.docx` (0.8 SU.889, session sx-tags; the JavaScript 0.14.0
//! `app/report/md-blocks.js` and `app/doc-docx.js`).
//!
//! `parse_markdown(md)` → blocks: headings 1–4, paragraphs, quotes, horizontal rules, bullet and numbered lists
//! (with two-space continuation lines), and tables (alignment from the separator row, escaped pipes kept).
//! `inline(s)` → runs of text with **bold**, *italic* / _italic_, `code` and backslash escapes.
//!
//! `doc_docx(blocks, title, creator, created_iso)` → the `.docx` bytes: the stored zip of `bcf.rs` holding the minimum
//! ECMA-376 WordprocessingML parts a word processor opens — `[Content_Types].xml`, `_rels/.rels`,
//! `word/_rels/document.xml.rels`, `word/styles.xml`, `word/document.xml`, `docProps/core.xml`. Headings use the
//! built-in style ids Heading1–Heading4 (so the reader's navigation pane lists them), lists are paragraphs with a
//! bullet or number and a hanging indent (no numbering part), tables carry single borders and a bold header row
//! repeated on each page. DOM-free.

#![allow(clippy::arithmetic_side_effects)]

use serde_json::Value as J;

use crate::bcf::zip;

/// One run of inline text, with its formatting.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    pub s: String,
    pub b: bool,
    pub i: bool,
    pub code: bool,
}

impl Run {
    pub fn to_json(&self) -> J {
        let mut o = serde_json::Map::new();
        o.insert("s".into(), J::String(self.s.clone()));
        if self.b {
            o.insert("b".into(), J::Bool(true));
        }
        if self.i {
            o.insert("i".into(), J::Bool(true));
        }
        if self.code {
            o.insert("code".into(), J::Bool(true));
        }
        J::Object(o)
    }
}

/// A Markdown block: the shapes `parseMarkdown` returns.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading { level: usize, runs: Vec<Run> },
    Para { runs: Vec<Run> },
    Quote { runs: Vec<Run> },
    Hr,
    List { ordered: bool, items: Vec<Vec<Run>> },
    Table { head: Vec<Vec<Run>>, align: Vec<char>, rows: Vec<Vec<Vec<Run>>> },
}

fn runs_json(runs: &[Run]) -> J {
    J::Array(runs.iter().map(Run::to_json).collect())
}

impl Block {
    /// The JS shape of a block (the `open` flag of a list is internal and never returned).
    pub fn to_json(&self) -> J {
        match self {
            Block::Heading { level, runs } => serde_json::json!({"t": "h", "level": *level, "runs": runs_json(runs)}),
            Block::Para { runs } => serde_json::json!({"t": "p", "runs": runs_json(runs)}),
            Block::Quote { runs } => serde_json::json!({"t": "quote", "runs": runs_json(runs)}),
            Block::Hr => serde_json::json!({"t": "hr"}),
            Block::List { ordered, items } => {
                let mut o = serde_json::Map::new();
                o.insert("t".into(), J::String(if *ordered { "ol" } else { "ul" }.into()));
                o.insert("items".into(), J::Array(items.iter().map(|it| runs_json(it)).collect()));
                J::Object(o)
            }
            Block::Table { head, align, rows } => serde_json::json!({
                "t": "table",
                "head": head.iter().map(|r| runs_json(r)).collect::<Vec<_>>(),
                "align": align.iter().map(|c| J::String(c.to_string())).collect::<Vec<_>>(),
                "rows": rows.iter().map(|row| row.iter().map(|c| runs_json(c)).collect::<Vec<_>>()).collect::<Vec<_>>(),
            }),
        }
    }
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn escape_char(c: char) -> bool {
    matches!(
        c,
        '\\' | '*' | '_' | '`' | '|' | '#' | '[' | ']' | '{' | '}' | '(' | ')' | '+' | '-' | '.' | '!' | '>' | '~'
    )
}

/// `inline(s)`: inline Markdown — **bold**, *italic* / _italic_, `code`, backslash escapes.
pub fn inline(s: &str) -> Vec<Run> {
    let cs: Vec<char> = s.chars().collect();
    let mut runs: Vec<Run> = Vec::new();
    let mut b = false;
    let mut i = false;
    let mut buf = String::new();
    let flush = |runs: &mut Vec<Run>, buf: &mut String, b: bool, i: bool| {
        if !buf.is_empty() {
            runs.push(Run { s: std::mem::take(buf), b, i, code: false });
        }
    };
    let mut k = 0usize;
    while k < cs.len() {
        let c = cs[k];
        if c == '\\' && k + 1 < cs.len() && escape_char(cs[k + 1]) {
            buf.push(cs[k + 1]);
            k += 2;
            continue;
        }
        if c == '`' {
            if let Some(pos) = cs.get(k + 1..).and_then(|r| r.iter().position(|&x| x == '`')) {
                let e = k + 1 + pos;
                if e > k {
                    flush(&mut runs, &mut buf, b, i);
                    runs.push(Run {
                        s: cs.get(k + 1..e).map(|r| r.iter().collect::<String>()).unwrap_or_default(),
                        b: false,
                        i: false,
                        code: true,
                    });
                    k = e + 1;
                    continue;
                }
            }
        }
        if c == '*' && k + 1 < cs.len() && cs[k + 1] == '*' {
            flush(&mut runs, &mut buf, b, i);
            b = !b;
            k += 2;
            continue;
        }
        if c == '*' || (c == '_' && (k == 0 || !is_word_char(cs[k - 1]) || i)) {
            flush(&mut runs, &mut buf, b, i);
            i = !i;
            k += 1;
            continue;
        }
        buf.push(c);
        k += 1;
    }
    flush(&mut runs, &mut buf, b, i);
    runs
}

/// `plainText(runs)`: the runs' text joined.
pub fn plain_text(runs: &[Run]) -> String {
    runs.iter().map(|r| r.s.as_str()).collect::<Vec<_>>().join("")
}

/// Split a table line on `|` that is not escaped.
fn cells(line: &str) -> Vec<String> {
    let mut s = line.trim().to_string();
    if s.starts_with('|') {
        s = s.get(1..).unwrap_or("").to_string();
    }
    if s.ends_with('|') && !s.ends_with("\\|") {
        s = s.get(..s.len().saturating_sub(1)).unwrap_or("").to_string();
    }
    let cs: Vec<char> = s.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut k = 0usize;
    while k < cs.len() {
        if cs[k] == '\\' && k + 1 < cs.len() {
            cur.push(cs[k]);
            cur.push(cs[k + 1]);
            k += 2;
            continue;
        }
        if cs[k] == '|' {
            out.push(cur.trim().to_string());
            cur.clear();
            k += 1;
            continue;
        }
        cur.push(cs[k]);
        k += 1;
    }
    out.push(cur.trim().to_string());
    out
}

fn is_sep_line(line: &str) -> bool {
    let mut t = line.trim().to_string();
    if t.starts_with('|') {
        t = t.get(1..).unwrap_or("").to_string();
    }
    if t.ends_with('|') {
        t = t.get(..t.len().saturating_sub(1)).unwrap_or("").to_string();
    }
    let parts: Vec<&str> = t.split('|').collect();
    if parts.is_empty() {
        return false;
    }
    for p in parts {
        let mut c = p.trim();
        if let Some(r) = c.strip_prefix(':') {
            c = r;
        }
        if let Some(r) = c.strip_suffix(':') {
            c = r;
        }
        if c.len() < 3 || !c.chars().all(|ch| ch == '-') {
            return false;
        }
    }
    true
}

fn strip_heading_tail(s: &str) -> String {
    // /\s+#+\s*$/
    let trimmed = s.trim_end();
    let cs: Vec<char> = trimmed.chars().collect();
    let mut n = cs.len();
    while n > 0 && cs[n - 1] == '#' {
        n -= 1;
    }
    if n == cs.len() {
        return s.to_string();
    }
    let before = &cs[..n];
    if before.last().is_some_and(|c| c.is_whitespace()) {
        let trimmed: String = before.iter().collect::<String>().trim_end().to_string();
        return trimmed;
    }
    s.to_string()
}

fn list_item(t: &str) -> Option<(bool, String)> {
    let cs: Vec<char> = t.chars().collect();
    if cs.is_empty() {
        return None;
    }
    let bullet = matches!(cs[0], '-' | '*' | '+');
    let mut idx = if bullet {
        1
    } else {
        let mut j = 0;
        while j < cs.len() && cs[j].is_ascii_digit() {
            j += 1;
        }
        if j == 0 || j >= cs.len() || !(cs[j] == '.' || cs[j] == ')') {
            return None;
        }
        j + 1
    };
    if idx >= cs.len() || !cs[idx].is_whitespace() {
        return None;
    }
    while idx < cs.len() && cs[idx].is_whitespace() {
        idx += 1;
    }
    Some((!bullet, cs.get(idx..).map(|r| r.iter().collect()).unwrap_or_default()))
}

fn quote_text(t: &str) -> Option<String> {
    let mut cs = t.chars();
    if cs.next()? != '>' {
        return None;
    }
    let rest: Vec<char> = cs.collect();
    let start = if rest.first().is_some_and(|c| c.is_whitespace()) { 1 } else { 0 };
    Some(rest.get(start..).map(|r| r.iter().collect()).unwrap_or_default())
}

/// `parseMarkdown(md)`: the blocks of a Markdown document.
pub fn parse_markdown(md: &str) -> Vec<Block> {
    let normalized = md.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut blocks: Vec<Block> = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let flush = |blocks: &mut Vec<Block>, para: &mut Vec<String>| {
        if !para.is_empty() {
            blocks.push(Block::Para { runs: inline(&para.join(" ")) });
            para.clear();
        }
    };
    let mut k = 0usize;
    while k < lines.len() {
        let line = lines[k];
        let t = line.trim();
        if t.is_empty() {
            flush(&mut blocks, &mut para);
            k += 1;
            continue;
        }
        // heading: ^(#{1,4})\s+(.*)$
        let cs: Vec<char> = t.chars().collect();
        let hashes = cs.iter().take_while(|c| **c == '#').count();
        if (1..=4).contains(&hashes) && cs.get(hashes).is_some_and(|c| c.is_whitespace()) {
            let rest: String = cs.get(hashes..).map(|r| r.iter().collect()).unwrap_or_default();
            let text = rest.trim_start();
            flush(&mut blocks, &mut para);
            blocks.push(Block::Heading { level: hashes, runs: inline(&strip_heading_tail(text)) });
            k += 1;
            continue;
        }
        // hr: ^(-{3,}|\*{3,}|_{3,})$
        if t.len() >= 3 && t.chars().all(|c| c == '-' || c == '*' || c == '_') && {
            let first = t.chars().next().unwrap_or('-');
            t.chars().all(|c| c == first)
        } {
            flush(&mut blocks, &mut para);
            blocks.push(Block::Hr);
            k += 1;
            continue;
        }
        // table
        if t.starts_with('|')
            && k + 1 < lines.len()
            && is_sep_line(lines[k + 1])
        {
            flush(&mut blocks, &mut para);
            let head = cells(t);
            let align: Vec<char> = cells(lines[k + 1])
                .iter()
                .map(|c| {
                    if c.len() >= 2 && c.starts_with(':') && c.ends_with(':') && c.chars().skip(1).take(c.len() - 2).all(|x| x == '-') {
                        'c'
                    } else if c.ends_with(':') {
                        'r'
                    } else {
                        'l'
                    }
                })
                .collect();
            let mut rows: Vec<Vec<String>> = Vec::new();
            k += 2;
            while k < lines.len() && lines[k].trim().starts_with('|') {
                rows.push(cells(lines[k]));
                k += 1;
            }
            k = k.saturating_sub(1);
            let n = head.len();
            let head_runs: Vec<Vec<Run>> = head.iter().map(|h| inline(h)).collect();
            let al: Vec<char> = (0..n).map(|j| align.get(j).copied().unwrap_or('l')).collect();
            let row_runs: Vec<Vec<Vec<Run>>> = rows
                .iter()
                .map(|r| (0..n).map(|j| inline(r.get(j).map(String::as_str).unwrap_or(""))).collect())
                .collect();
            blocks.push(Block::Table { head: head_runs, align: al, rows: row_runs });
            k += 1;
            continue;
        }
        // list item
        if let Some((ordered, text)) = list_item(t) {
            flush(&mut blocks, &mut para);
            let runs = inline(&text);
            if let Some(Block::List { ordered: o, items }) = blocks.last_mut() {
                if *o == ordered {
                    items.push(runs);
                    k += 1;
                    continue;
                }
            }
            blocks.push(Block::List { ordered, items: vec![runs] });
            k += 1;
            continue;
        }
        // quote
        if let Some(q) = quote_text(t) {
            flush(&mut blocks, &mut para);
            blocks.push(Block::Quote { runs: inline(&q) });
            k += 1;
            continue;
        }
        // list continuation: two or more leading spaces
        let lead = line.chars().take_while(|c| c.is_whitespace()).count();
        if para.is_empty() && lead >= 2 {
            if let Some(Block::List { items, .. }) = blocks.last_mut() {
                if let Some(last) = items.last_mut() {
                    last.push(Run { s: " ".to_string(), b: false, i: false, code: false });
                    last.extend(inline(t));
                    k += 1;
                    continue;
                }
            }
        }
        para.push(t.to_string());
        k += 1;
    }
    flush(&mut blocks, &mut para);
    blocks
}

// ------------------------------------------------------------------------------------------------------------ the docx
/// Text for XML: the five entities, and characters XML 1.0 does not allow dropped.
fn x(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| {
            matches!(*c, '\u{9}' | '\u{a}' | '\u{d}')
                || (' '..='\u{d7ff}').contains(c)
                || ('\u{e000}'..='\u{fffd}').contains(c)
                || ('\u{10000}'..='\u{10ffff}').contains(c)
        })
        .collect();
    cleaned
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";

fn runs_xml(rs: &[Run], base_b: bool, base_i: bool) -> String {
    let mut out = String::new();
    for r in rs {
        let b = r.b || base_b;
        let i = r.i || base_i;
        let mut pr = String::new();
        if b {
            pr.push_str("<w:b/>");
        }
        if i {
            pr.push_str("<w:i/>");
        }
        if r.code {
            pr.push_str("<w:rFonts w:ascii=\"Courier New\" w:hAnsi=\"Courier New\" w:cs=\"Courier New\"/>");
        }
        out.push_str("<w:r>");
        if !pr.is_empty() {
            out.push_str("<w:rPr>");
            out.push_str(&pr);
            out.push_str("</w:rPr>");
        }
        out.push_str("<w:t xml:space=\"preserve\">");
        out.push_str(&x(&r.s));
        out.push_str("</w:t></w:r>");
    }
    out
}

fn para(inner: &str, ppr: &str) -> String {
    let mut s = String::from("<w:p>");
    if !ppr.is_empty() {
        s.push_str("<w:pPr>");
        s.push_str(ppr);
        s.push_str("</w:pPr>");
    }
    s.push_str(inner);
    s.push_str("</w:p>");
    s
}

fn body_xml(blocks: &[Block]) -> String {
    let mut out: Vec<String> = Vec::new();
    for b in blocks {
        match b {
            Block::Heading { level, runs } => {
                out.push(para(&runs_xml(runs, false, false), &format!("<w:pStyle w:val=\"Heading{}\"/>", (*level).min(4))));
            }
            Block::Para { runs } => out.push(para(&runs_xml(runs, false, false), "")),
            Block::Quote { runs } => out.push(para(&runs_xml(runs, false, true), "<w:ind w:left=\"567\"/>")),
            Block::Hr => out.push(para("", "<w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"auto\"/></w:pBdr>")),
            Block::List { ordered, items } => {
                for (i, it) in items.iter().enumerate() {
                    let bullet = if *ordered { format!("{}.", i + 1) } else { "•".to_string() };
                    let inner = format!(
                        "<w:r><w:t xml:space=\"preserve\">{bullet}</w:t></w:r><w:r><w:tab/></w:r>{}",
                        runs_xml(it, false, false)
                    );
                    out.push(para(
                        &inner,
                        "<w:pStyle w:val=\"ListParagraph\"/><w:tabs><w:tab w:val=\"left\" w:pos=\"567\"/></w:tabs><w:ind w:left=\"567\" w:hanging=\"425\"/>",
                    ));
                }
            }
            Block::Table { head, align, rows } => {
                let cell = |rs: &[Run], j: usize, is_head: bool| -> String {
                    let mut ppr = String::from("<w:spacing w:before=\"0\" w:after=\"0\"/>");
                    if !is_head {
                        match align.get(j).copied().unwrap_or('l') {
                            'r' => ppr.push_str("<w:jc w:val=\"right\"/>"),
                            'c' => ppr.push_str("<w:jc w:val=\"center\"/>"),
                            _ => {}
                        }
                    }
                    format!(
                        "<w:tc><w:tcPr><w:tcW w:w=\"0\" w:type=\"auto\"/></w:tcPr>{}</w:tc>",
                        para(&runs_xml(rs, is_head, false), &ppr)
                    )
                };
                let border: String = ["top", "left", "bottom", "right", "insideH", "insideV"]
                    .iter()
                    .map(|s| format!("<w:{s} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"808080\"/>"))
                    .collect();
                let mut tbl = String::from("<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblBorders>");
                tbl.push_str(&border);
                tbl.push_str("</w:tblBorders><w:tblCellMar><w:left w:w=\"80\" w:type=\"dxa\"/><w:right w:w=\"80\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr><w:tblGrid>");
                for _ in head {
                    tbl.push_str("<w:gridCol/>");
                }
                tbl.push_str("</w:tblGrid><w:tr><w:trPr><w:tblHeader/></w:trPr>");
                for (j, h) in head.iter().enumerate() {
                    tbl.push_str(&cell(h, j, true));
                }
                tbl.push_str("</w:tr>");
                for r in rows {
                    tbl.push_str("<w:tr>");
                    for (j, c) in r.iter().enumerate() {
                        tbl.push_str(&cell(c, j, false));
                    }
                    tbl.push_str("</w:tr>");
                }
                tbl.push_str("</w:tbl>");
                out.push(tbl);
                out.push(para("", ""));
            }
        }
    }
    out.join("")
}

fn styles_xml() -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles ");
    s.push_str(NS);
    s.push_str("><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:cs=\"Calibri\"/><w:sz w:val=\"21\"/><w:szCs w:val=\"21\"/><w:lang w:val=\"en-US\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"264\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\n<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>\n");
    let before = [0, 360, 280, 200, 160];
    let after = [0, 160, 120, 80, 60];
    let sz = [0, 36, 28, 24, 22];
    let mut parts: Vec<String> = Vec::new();
    for n in 1..=4usize {
        parts.push(format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"Heading{n}\"><w:name w:val=\"heading {n}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:uiPriority w:val=\"9\"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before=\"{}\" w:after=\"{}\"/><w:outlineLvl w:val=\"{}\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"{}\"/><w:szCs w:val=\"{}\"/></w:rPr></w:style>",
            before[n], after[n], n - 1, sz[n], sz[n]
        ));
    }
    s.push_str(&parts.join("\n"));
    s.push_str("\n<w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\"><w:name w:val=\"List Paragraph\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"60\"/></w:pPr></w:style>\n</w:styles>");
    s
}

/// The ISO time without milliseconds (`new Date(x).toISOString()`'s `.dddZ` removed). Spec gap: the caller passes an
/// ISO UTC timestamp; no clock is read here.
fn iso_utc(created: &str) -> String {
    if let Some(stripped) = created.strip_suffix('Z') {
        if let Some(dot) = stripped.rfind('.') {
            let frac = stripped.get(dot + 1..).unwrap_or("");
            if !frac.is_empty() && frac.chars().all(|c| c.is_ascii_digit()) {
                return format!("{}Z", stripped.get(..dot).unwrap_or(stripped));
            }
        }
        return created.to_string();
    }
    created.to_string()
}

fn u8s(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

/// `docDocx(blocks, { title, creator, created })`: the `.docx` bytes.
pub fn doc_docx(blocks: &[Block], title: &str, creator: &str, created_iso: &str) -> Vec<u8> {
    let when = iso_utc(created_iso);
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>".to_string();
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>".to_string();
    let doc_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>".to_string();
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document {NS}><w:body>{}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" w:header=\"567\" w:footer=\"567\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>",
        body_xml(blocks)
    );
    let core = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><dcterms:created xsi:type=\"dcterms:W3CDTF\">{}</dcterms:created></cp:coreProperties>",
        x(title),
        x(creator),
        when
    );
    let entries: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".to_string(), u8s(&content_types)),
        ("_rels/.rels".to_string(), u8s(&rels)),
        ("word/_rels/document.xml.rels".to_string(), u8s(&doc_rels)),
        ("word/styles.xml".to_string(), u8s(&styles_xml())),
        ("word/document.xml".to_string(), u8s(&document)),
        ("docProps/core.xml".to_string(), u8s(&core)),
    ];
    zip(&entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn docx_markdown_parser_matches_oracle() {
        // Node oracle values from app/report/md-blocks.js (2026-12-20).
        let inl = inline("Hello **bold** and *it* and _it2_ and `code` and \\*x\\*");
        assert_eq!(
            serde_json::to_string(&runs_json(&inl)).unwrap_or_default(),
            r#"[{"s":"Hello "},{"s":"bold","b":true},{"s":" and "},{"s":"it","i":true},{"s":" and "},{"s":"it2","i":true},{"s":" and "},{"s":"code","code":true},{"s":" and *x*"}]"#
        );
        let inl2 = inline("a_b_c **x");
        assert_eq!(plain_text(&inl2), "a_b_c x");
        let inl3 = inline("**A**b");
        assert_eq!(plain_text(&inl3), "Ab");
        assert_eq!(inl2[1].b, true);

        let md = "# Title  #\n\nIntro line one\nline two with **bold** and `c`.\n\n- one\n- two\n  cont\n\n1. first\n2. second\n\n> quoted *text*\n\n---\n\n| A | B | C |\n|:---|---:|:---:|\n| x | y \\| z | **w** |\n| p | q | r |\n\n### H3\n#### H4\n##### H5\n\n```\ncode fence?\n```\n";
        let blocks = parse_markdown(md);
        let got: Vec<J> = blocks.iter().map(Block::to_json).collect();
        let want: Vec<J> = serde_json::from_str(include_str!("doc_docx_parser_oracle.json")).unwrap_or_default();
        assert_eq!(got, want);
    }

    #[test]
    fn docx_writer_parts_match_oracle() {
        // Node oracle values from app/doc-docx.js (2026-12-20).
        let blocks = parse_markdown("# Hello\n\nA **bold** para with `code`.\n\n- a\n- b\n\n| H1 | H2 |\n|---|---:|\n| 1 | 2 |\n\n> quote\n");
        let doc = doc_docx(&blocks, "Doc & <Test>", "BimCraft", "2026-12-20T12:34:56.789Z");
        assert_eq!(doc.len(), 7586);
        assert_eq!(&doc[..8], &[80, 75, 3, 4, 20, 0, 0, 8]);
        let doc_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t xml:space="preserve">Hello</w:t></w:r></w:p><w:p><w:r><w:t xml:space="preserve">A </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">bold</w:t></w:r><w:r><w:t xml:space="preserve"> para with </w:t></w:r><w:r><w:rPr><w:rFonts w:ascii="Courier New" w:hAnsi="Courier New" w:cs="Courier New"/></w:rPr><w:t xml:space="preserve">code</w:t></w:r><w:r><w:t xml:space="preserve">.</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val="ListParagraph"/><w:tabs><w:tab w:val="left" w:pos="567"/></w:tabs><w:ind w:left="567" w:hanging="425"/></w:pPr><w:r><w:t xml:space="preserve">•</w:t></w:r><w:r><w:tab/></w:r><w:r><w:t xml:space="preserve">a</w:t></w:r></w:p><w:p><w:pPr><w:pStyle w:val="ListParagraph"/><w:tabs><w:tab w:val="left" w:pos="567"/></w:tabs><w:ind w:left="567" w:hanging="425"/></w:pPr><w:r><w:t xml:space="preserve">•</w:t></w:r><w:r><w:tab/></w:r><w:r><w:t xml:space="preserve">b</w:t></w:r></w:p><w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="808080"/><w:left w:val="single" w:sz="4" w:space="0" w:color="808080"/><w:bottom w:val="single" w:sz="4" w:space="0" w:color="808080"/><w:right w:val="single" w:sz="4" w:space="0" w:color="808080"/><w:insideH w:val="single" w:sz="4" w:space="0" w:color="808080"/><w:insideV w:val="single" w:sz="4" w:space="0" w:color="808080"/></w:tblBorders><w:tblCellMar><w:left w:w="80" w:type="dxa"/><w:right w:w="80" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol/><w:gridCol/></w:tblGrid><w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">H1</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">H2</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:t xml:space="preserve">1</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="right"/></w:pPr><w:r><w:t xml:space="preserve">2</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p></w:p><w:p><w:pPr><w:ind w:left="567"/></w:pPr><w:r><w:rPr><w:i/></w:rPr><w:t xml:space="preserve">quote</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134" w:header="567" w:footer="567" w:gutter="0"/></w:sectPr></w:body></w:document>"#;
        let core = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>Doc &amp; &lt;Test&gt;</dc:title><dc:creator>BimCraft</dc:creator><dcterms:created xsi:type="dcterms:W3CDTF">2026-12-20T12:34:56Z</dcterms:created></cp:coreProperties>"#;
        let has = |hay: &[u8], needle: &str| hay.windows(needle.len()).any(|w| w == needle.as_bytes());
        assert!(has(&doc, doc_xml), "document.xml differs from the oracle");
        assert!(has(&doc, core), "core.xml differs from the oracle");
        // XML escaping.
        assert_eq!(x("a & <b> \"c\" \u{1}"), "a &amp; &lt;b&gt; &quot;c&quot; ");
        // inline json sanity for the blocks json helper.
        let _ = json!({"t": "hr"});
    }
}
