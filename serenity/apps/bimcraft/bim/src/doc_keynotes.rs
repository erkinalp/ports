//! keynotes.js (0.8 EG.56) — the numbered keynote legend of a sheet: a keynote file read (`number<TAB|,|;>text`),
//! the legend built from a model's layers and classifications, plain editable lines, wrapped columns and sheet text
//! items. DOM-free and import-free (the JavaScript 0.14.0 `app/keynotes.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use serde_json::{Map, Value as J};

use crate::js::{self, OMap, locale_cmp, num_str};

pub const MAX_NOTES: usize = 5000;
pub const MAX_TEXT: usize = 160;
pub const MAX_LEGEND: usize = 60;
pub const LEGEND_COLUMN_GAP: f64 = 4.0;
const PT_MM: f64 = 25.4 / 72.0;

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn obj(pairs: Vec<(&str, J)>) -> J {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    J::Object(m)
}
fn sval(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}

/// `clean(s, n)`: control characters to spaces, whitespace folded, trimmed, cut to n characters.
pub fn clean(s: &str, n: usize) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let u = c as u32;
        if u <= 0x1f || u == 0x7f {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect()
}

#[derive(Debug, Clone, Default)]
pub struct KeynoteFile {
    /// key (lower-cased) → text, in first-seen order (a repeated key keeps its place and takes the new text).
    pub notes: OMap<String, String>,
    pub rows: usize,
    pub bad: usize,
}

fn csv_cells(line: &str) -> Vec<String> {
    let cs: Vec<char> = line.chars().collect();
    let n = cs.len();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < n {
        if cs[i] == ',' || cs[i] == ';' {
            i += 1;
            continue;
        }
        if cs[i] == '"' {
            // "((?:[^"]|"")*)" — a quoted cell when the closing quote is there
            let mut j = i + 1;
            let mut s = String::new();
            let mut closed = false;
            while j < n {
                if cs[j] == '"' {
                    if j + 1 < n && cs[j + 1] == '"' {
                        s.push('"');
                        j += 2;
                        continue;
                    }
                    closed = true;
                    j += 1;
                    break;
                }
                s.push(cs[j]);
                j += 1;
            }
            if closed {
                out.push(s);
                i = j;
                continue;
            }
        }
        let mut j = i;
        let mut s = String::new();
        while j < n && cs[j] != ',' && cs[j] != ';' {
            s.push(cs[j]);
            j += 1;
        }
        out.push(s);
        i = j;
    }
    out
}

/// `parseKeynoteFile(text)`: a keynote file, any numbering; nothing is bundled.
pub fn parse_keynote_file(text: &str) -> KeynoteFile {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    // split on CRLF, CR or LF
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let cs: Vec<char> = body.chars().collect();
    let mut i = 0usize;
    while i < cs.len() {
        let c = cs[i];
        if c == '\r' {
            lines.push(std::mem::take(&mut cur));
            if i + 1 < cs.len() && cs[i + 1] == '\n' {
                i += 1;
            }
        } else if c == '\n' {
            lines.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
        i += 1;
    }
    lines.push(cur);
    let mut notes: OMap<String, String> = OMap::new();
    let mut rows = 0usize;
    let mut bad = 0usize;
    for (idx, line) in lines.iter().enumerate() {
        if rows >= MAX_NOTES {
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        let cells: Vec<String> = if line.contains('\t') {
            line.split('\t').map(str::to_string).collect()
        } else if line.trim_start().starts_with('"') {
            csv_cells(line)
        } else {
            match line.find([',', ';']) {
                Some(k) => {
                    let cs: Vec<char> = line.chars().collect();
                    vec![cs[..k].iter().collect(), cs[k + 1..].iter().collect()]
                }
                None => vec![line.clone()],
            }
        };
        let key = clean(cells.first().map(String::as_str).unwrap_or(""), 40);
        let txt = clean(&cells.iter().skip(1).cloned().collect::<Vec<_>>().join(" "), MAX_TEXT);
        if key.is_empty() || txt.is_empty() {
            bad += 1;
            continue;
        }
        if idx == 0 && is_header(&key, &txt) {
            continue;
        }
        notes.set(key.to_lowercase(), txt);
        rows += 1;
    }
    KeynoteFile { notes, rows, bad }
}

fn is_header(key: &str, txt: &str) -> bool {
    let k = key.to_lowercase();
    let t = txt.to_lowercase();
    let key_ok = matches!(k.as_str(), "keynote" | "key" | "code" | "number" | "no." | "no" | "id");
    let txt_ok = matches!(t.as_str(), "text" | "note" | "description" | "title" | "name" | "keynote");
    key_ok && txt_ok
}

#[derive(Debug, Clone, PartialEq)]
pub struct LegendEntry {
    pub n: usize,
    pub kind: String,
    pub key: String,
    pub text: String,
    pub count: f64,
}

impl LegendEntry {
    pub fn json(&self) -> J {
        obj(vec![
            ("n", jnum(self.n as f64)),
            ("kind", jstr(&self.kind)),
            ("key", jstr(&self.key)),
            ("text", jstr(&self.text)),
            ("count", jnum(self.count)),
        ])
    }
}

fn order_of(kind: &str) -> i32 {
    match kind {
        "classification" => 0,
        "layer" => 1,
        _ => 1,
    }
}

/// `buildLegend(entries, { notes, skip, max })`: unique entries by kind and key, file text or given text or key,
/// classifications first then layers, by numeric key collation.
pub fn build_legend(
    entries: &[J],
    notes: Option<&OMap<String, String>>,
    skip: Option<&dyn Fn(&str, &str) -> bool>,
    max: usize,
) -> Vec<LegendEntry> {
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut list: Vec<LegendEntry> = Vec::new();
    for e in entries {
        let key = clean(&sval(e.get("key")), 80);
        let kind_raw = sval(e.get("kind"));
        if key.is_empty() || skip.is_some_and(|f| f(&kind_raw, &key)) {
            continue;
        }
        let id = format!("{kind_raw}|{}", key.to_lowercase());
        if !seen.insert(id) {
            continue;
        }
        let file_text = notes.and_then(|m| {
            m.get(&key.to_lowercase())
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    let code = clean(&sval(e.get("code")), 40).to_lowercase();
                    m.get(&code).filter(|s| !s.is_empty())
                })
                .cloned()
        });
        let raw_text = file_text
            .filter(|s| !s.is_empty())
            .or_else(|| {
                let t = sval(e.get("text"));
                if !t.is_empty() { Some(t) } else { None }
            })
            .unwrap_or_else(|| key.clone());
        let count_num = match e.get("count") {
            Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
            Some(J::String(s)) => js::str_num(s),
            Some(J::Bool(b)) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        let count = if !count_num.is_finite() || count_num == 0.0 { 0.0 } else { js::round(count_num).max(0.0) };
        list.push(LegendEntry {
            n: 0,
            kind: if kind_raw == "classification" { "classification".into() } else { "layer".into() },
            key,
            text: clean(&raw_text, MAX_TEXT),
            count,
        });
    }
    list.sort_by(|a, b| order_of(&a.kind).cmp(&order_of(&b.kind)).then_with(|| locale_cmp(&a.key, &b.key)));
    list.into_iter()
        .take(max)
        .enumerate()
        .map(|(i, mut e)| {
            e.n = i + 1;
            e
        })
        .collect()
}

/// `legendToText(legend)`: plain editable lines `n<TAB>text`.
pub fn legend_to_text(legend: &[LegendEntry]) -> String {
    legend.iter().map(|e| format!("{}\t{}", e.n, e.text)).collect::<Vec<_>>().join("\n")
}

/// `legendFromText(text, legend)`: a line `n<TAB>text` (or `n text`) changes entry n's text or removes it.
pub fn legend_from_text(text: &str, legend: &[LegendEntry]) -> Vec<LegendEntry> {
    let mut by: std::collections::HashMap<usize, &LegendEntry> = std::collections::HashMap::new();
    for e in legend {
        by.insert(e.n, e);
    }
    let mut out: Vec<LegendEntry> = Vec::new();
    let mut cur = String::new();
    let cs: Vec<char> = text.chars().collect();
    let mut lines: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < cs.len() {
        let c = cs[i];
        if c == '\r' {
            lines.push(std::mem::take(&mut cur));
            if i + 1 < cs.len() && cs[i + 1] == '\n' {
                i += 1;
            }
        } else if c == '\n' {
            lines.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
        i += 1;
    }
    lines.push(cur);
    for raw in lines {
        let l: Vec<char> = raw.chars().collect();
        let mut p = 0usize;
        while p < l.len() && l[p].is_whitespace() {
            p += 1;
        }
        let ds = p;
        while p < l.len() && p - ds < 3 && l[p].is_ascii_digit() {
            p += 1;
        }
        if p == ds {
            continue;
        }
        let num_str_digits: String = l[ds..p].iter().collect();
        let n: usize = match num_str_digits.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let ws = p;
        while p < l.len() && (l[p] == '\t' || l[p] == ' ') {
            p += 1;
        }
        if p == ws {
            continue;
        }
        let rest: String = l[p..].iter().collect();
        let Some(e) = by.get(&n) else { continue };
        if out.iter().any(|o| o.n == e.n) {
            continue;
        }
        let t = clean(&rest, MAX_TEXT);
        out.push(LegendEntry {
            n: e.n,
            kind: e.kind.clone(),
            key: e.key.clone(),
            text: if t.is_empty() { e.key.clone() } else { t },
            count: e.count,
        });
    }
    out
}

#[derive(Clone, Default)]
pub struct LegendOpts<'a> {
    pub size: Option<f64>,
    pub gap: Option<f64>,
    pub title: Option<String>,
    pub width: Option<f64>,
    pub max_height: Option<f64>,
    pub max_columns: Option<f64>,
    pub measure: Option<&'a dyn Fn(&str, f64) -> f64>,
}

impl<'a> LegendOpts<'a> {
    fn size(&self) -> f64 {
        self.size.unwrap_or(7.0)
    }
    fn gap(&self) -> f64 {
        self.gap.unwrap_or(3.0)
    }
    fn title(&self) -> &str {
        self.title.as_deref().unwrap_or("")
    }
    fn measure(&self) -> &dyn Fn(&str, f64) -> f64 {
        match self.measure {
            Some(f) => f,
            None => &estimate,
        }
    }
}

fn estimate(s: &str, size: f64) -> f64 {
    s.chars().count() as f64 * size * PT_MM * 0.52
}

fn wrap_words(text: &str, room: f64, size: f64, measure: &dyn Fn(&str, f64) -> f64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for raw_word in text.split(' ') {
        let mut word: Vec<char> = raw_word.chars().collect();
        let joined = if line.is_empty() { raw_word.to_string() } else { format!("{line} {raw_word}") };
        if measure(&joined, size) <= room {
            line = joined;
            continue;
        }
        if !line.is_empty() {
            out.push(std::mem::take(&mut line));
        }
        loop {
            let w: String = word.iter().collect();
            if word.len() > 1 && measure(&w, size) > room {
                let mut k = word.len() - 1;
                loop {
                    let part: String = word[..k].iter().collect();
                    if k > 1 && measure(&part, size) > room {
                        k -= 1;
                    } else {
                        break;
                    }
                }
                out.push(word[..k].iter().collect());
                word = word[k..].to_vec();
            } else {
                break;
            }
        }
        line = word.iter().collect();
    }
    if !line.is_empty() {
        out.push(line);
    }
    if out.is_empty() { vec![String::new()] } else { out }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LegendColumnEntry {
    pub e: LegendEntry,
    pub lines: Vec<String>,
    pub top: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LegendLayout {
    pub columns: Vec<Vec<LegendColumnEntry>>,
    pub width: f64,
    pub lead: f64,
    pub height: f64,
}

/// `legendLayout(legend, opts)`: the wrapped legend — columns of entries, an entry never split between columns.
pub fn legend_layout(legend: &[LegendEntry], opts: &LegendOpts) -> LegendLayout {
    let size = opts.size();
    let gap = opts.gap();
    let title = opts.title();
    let width = opts.width.unwrap_or(70.0);
    let max_height = opts.max_height.unwrap_or(0.0);
    let max_columns = opts.max_columns.unwrap_or(4.0);
    let measure = opts.measure();
    let w = if width > 0.0 { width } else { 70.0 };
    let lead = size * PT_MM * 1.35;
    let head = if title.is_empty() { 0.0 } else { size + gap + 2.0 };
    let mut columns: Vec<Vec<LegendColumnEntry>> = vec![Vec::new()];
    let mut used = 0.0;
    let mut tallest = 0.0f64;
    for e in legend {
        let lines = wrap_words(&e.text, (w - 7.0).max(10.0), size, measure);
        let h = size + gap + (lines.len() as f64 - 1.0) * lead;
        let last_len = columns.last().map(|c| c.len()).unwrap_or(0);
        if max_height > 0.0 && last_len > 0 && (columns.len() as f64) < max_columns && head + used + h > max_height {
            columns.push(Vec::new());
            used = 0.0;
        }
        if let Some(last) = columns.last_mut() {
            last.push(LegendColumnEntry { e: e.clone(), lines, top: used });
        }
        used += h;
        tallest = tallest.max(used);
    }
    let height = if legend.is_empty() { 0.0 } else { head + tallest };
    LegendLayout { columns, width: w, lead, height }
}

/// `legendHeight(legend, opts)` (mm): wrapped when a width or max height is given, else the title and a line per entry.
pub fn legend_height(legend: &[LegendEntry], opts: &LegendOpts) -> f64 {
    if legend.is_empty() {
        return 0.0;
    }
    let width = opts.width.unwrap_or(0.0);
    let max_height = opts.max_height.unwrap_or(0.0);
    if width > 0.0 || max_height > 0.0 {
        return legend_layout(legend, opts).height;
    }
    let size = opts.size();
    let gap = opts.gap();
    let head = if opts.title().is_empty() { 0.0 } else { size + gap + 2.0 };
    head + legend.len() as f64 * (size + gap)
}

fn text_item(s: &str, x: f64, y: f64, size: f64, bold: bool) -> J {
    let mut m = Map::new();
    m.insert("t".into(), jstr("text"));
    m.insert("s".into(), jstr(s));
    m.insert("x".into(), jnum(x));
    m.insert("y".into(), jnum(y));
    m.insert("size".into(), jnum(size));
    m.insert("align".into(), jstr("left"));
    if bold {
        m.insert("bold".into(), J::Bool(true));
    }
    J::Object(m)
}

/// `legendItems(legend, { x, y, size, gap, title, width, maxHeight, maxColumns, measure })`: sheet text items.
pub fn legend_items(legend: &[LegendEntry], x: f64, y: f64, opts: &LegendOpts) -> Vec<J> {
    let size = opts.size();
    let gap = opts.gap();
    let title = opts.title();
    let width = opts.width.unwrap_or(0.0);
    let max_height = opts.max_height.unwrap_or(0.0);
    let mut items: Vec<J> = Vec::new();
    if width > 0.0 || max_height > 0.0 {
        let lay = legend_layout(legend, opts);
        if !title.is_empty() {
            items.push(text_item(&clean(title, 60), x, y, size + 1.5, true));
        }
        let y0 = if title.is_empty() { y } else { y - (size + gap + 2.0) };
        for (c, col) in lay.columns.iter().enumerate() {
            let left = x + c as f64 * (lay.width + LEGEND_COLUMN_GAP);
            for ent in col {
                items.push(text_item(&ent.e.n.to_string(), left, y0 - ent.top, size, true));
                for (i, s) in ent.lines.iter().enumerate() {
                    items.push(text_item(s, left + 7.0, y0 - ent.top - i as f64 * lay.lead, size, false));
                }
            }
        }
        return items;
    }
    let mut yy = y;
    if !title.is_empty() {
        items.push(text_item(&clean(title, 60), x, yy, size + 1.5, true));
        yy -= size + gap + 2.0;
    }
    for e in legend {
        items.push(text_item(&e.n.to_string(), x, yy, size, true));
        items.push(text_item(&e.text, x + 7.0, yy, size, false));
        yy -= size + gap;
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }
    const FILE: &str = "keynote\ttext\tcol\nA1\tFire-rated wall\nA2\t, second note, here\n\"B1\",\"Quoted \"\"note\"\"\"\nB2;Semi note\n\nbadline\nC1\t\u{0}clean\u{1} me\n12345678901234567890123456789012345678901234567890\tlong key\nA1\trepeated key\n";

    #[test]
    fn keynotes_parse_legend_text_wrap_and_items_match_the_js_oracle() {
        let o = j(include_str!("doc_keynotes_oracle.json"));
        let pf = parse_keynote_file(FILE);
        let notes_j = J::Array(pf.notes.iter().map(|(k, v)| J::Array(vec![jstr(k), jstr(v)])).collect());
        assert_eq!(jnum(pf.rows as f64), o["parse"]["rows"]);
        assert_eq!(jnum(pf.bad as f64), o["parse"]["bad"]);
        assert_eq!(notes_j, o["parse"]["notes"]);
        let pe = parse_keynote_file("");
        assert_eq!((pe.rows, pe.bad, pe.notes.len()), (0, 0, 0));
        assert_eq!(jnum(MAX_NOTES as f64), o["limits"][0]);
        assert_eq!(jnum(MAX_TEXT as f64), o["limits"][1]);
        assert_eq!(jnum(MAX_LEGEND as f64), o["limits"][2]);

        let entries = j(
            r#"[{"kind":"layer","key":"A-WALL","text":"Walls","count":12.4},{"kind":"classification","key":"C-10","code":"A1","text":"Classification","count":3},{"kind":"layer","key":"a-wall","text":"dup"},{"kind":"classification","key":"","text":"skip"},{"kind":"layer","key":"D-DOOR","text":"Doors","count":-5},{"kind":"x","key":"A2","text":"Other kind","count":"7"},{"kind":"classification","key":"C-2","text":"Second class"}]"#,
        );
        let arr = entries.as_array().cloned().unwrap_or_default();
        let leg = build_legend(&arr, Some(&pf.notes), None, MAX_LEGEND);
        assert_eq!(J::Array(leg.iter().map(LegendEntry::json).collect()), o["legend"]);
        let leg_nn = build_legend(&arr, None, None, 3);
        assert_eq!(J::Array(leg_nn.iter().map(LegendEntry::json).collect()), o["legendNoNotes"]);
        let skip = |kind: &str, key: &str| kind == "layer" && key.to_uppercase() == "A-WALL";
        let leg_skip = build_legend(&arr, None, Some(&skip), MAX_LEGEND);
        assert_eq!(J::Array(leg_skip.iter().map(LegendEntry::json).collect()), o["legendSkip"]);

        assert_eq!(legend_to_text(&leg), o["text"].as_str().unwrap_or(""));
        let ft = legend_from_text("1\tChanged one\n99\tNo such\n2 Second text\n2\tDup\n", &leg);
        assert_eq!(J::Array(ft.iter().map(LegendEntry::json).collect()), o["fromText"]);

        let plain = LegendOpts::default();
        assert_eq!(jnum(legend_height(&leg, &plain)), o["height"]["plain"]);
        let with_title = LegendOpts { title: Some("Key".into()), ..Default::default() };
        assert_eq!(jnum(legend_height(&leg, &with_title)), o["height"]["title"]);
        assert_eq!(jnum(legend_height(&[], &with_title)), o["height"]["empty"]);

        let wrap = LegendOpts {
            size: Some(7.0),
            gap: Some(3.0),
            title: Some("Keynotes".into()),
            width: Some(70.0),
            max_height: Some(40.0),
            max_columns: Some(3.0),
            measure: None,
        };
        let lay = legend_layout(&leg, &wrap);
        let cols: Vec<J> = lay
            .columns
            .iter()
            .map(|c| J::Array(c.iter().map(|x| json!({"n": x.e.n, "key": x.e.key, "lines": x.lines, "top": jnum(x.top)})).collect()))
            .collect();
        let lay_j = json!({"width": jnum(lay.width), "lead": jnum(lay.lead), "height": jnum(lay.height), "columns": J::Array(cols)});
        assert_eq!(lay_j, o["layout"]);
        assert_eq!(jnum(legend_height(&leg, &wrap)), o["heightWrap"]);

        let measure = |s: &str, sz: f64| s.chars().count() as f64 * sz * 0.3;
        let items = legend_items(&leg, 16.0, 60.0, &LegendOpts { measure: Some(&measure), ..wrap.clone() });
        assert_eq!(J::Array(items), o["items"]);
        let plain_items_opts = LegendOpts { size: Some(7.0), gap: Some(3.0), title: Some("Keynotes".into()), ..Default::default() };
        let items_plain = legend_items(&leg, 16.0, 60.0, &plain_items_opts);
        assert_eq!(J::Array(items_plain), o["itemsPlain"]);
        let items_nt = legend_items(&leg, 10.0, 50.0, &LegendOpts::default());
        assert_eq!(J::Array(items_nt), o["itemsNoTitle"]);
    }
}
