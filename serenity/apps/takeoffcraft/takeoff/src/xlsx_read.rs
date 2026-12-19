//! `xlsx-read.js` — the first worksheet of an Excel (.xlsx) workbook as rows of text (0.8 EG.51): a zip reader over the
//! central directory, deflate-raw entries, then the workbook's first sheet through its relationship part, the shared
//! strings and the sheet's cells read with the same small, strict patterns as the JS.
//!
//!   `XLSX_ENTRY`, `XLSX_CELLS`, `XLSX_ROWS`, `XLSX_COLS` (the JS `XLSX_LIMIT`)
//!   `zip_entries(bytes)` → the central-directory entries in order (name, `ZipEntry`), or None
//!   `read_xlsx_rows(bytes)` → `{ ok: true, rows: [[string…]…], sheet }` | `{ ok: false, code, error }`
//!     code: `zip` | `big` | `empty` | `sheet` | `unsupported`
//!
//! A workbook is an untrusted file: sizes are bounded before anything is inflated, a formula is never run (the cached
//! value is what is read), and nothing in it is followed (no links, no macros, no external data). Spec gaps (the JS
//! runs on an engine): a numeric XML entity that names a lone UTF-16 surrogate becomes a single character the JS keeps
//! as a lone surrogate, which Rust cannot hold, so it is dropped; an invalid UTF-8 byte sequence decodes with the
//! replacement character as `TextDecoder` does.

use serde_json::{Value, json};

use crate::jv;

/// `XLSX_LIMIT.entry` (bytes of one entry, stored or inflated).
pub const XLSX_ENTRY: usize = 40_000_000;
/// `XLSX_LIMIT.cells` (cells read from the first sheet, and shared-string items).
pub const XLSX_CELLS: usize = 400_000;
/// `XLSX_LIMIT.rows` (the largest row number read).
pub const XLSX_ROWS: usize = 100_000;
/// `XLSX_LIMIT.cols` (the largest column index read).
pub const XLSX_COLS: usize = 200;

/// One central-directory entry (`{ method, csize, usize, offset }` in the JS).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipEntry {
    pub method: u16,
    pub csize: u32,
    pub usize_: u32,
    pub offset: u32,
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    let s = b.get(i..i.checked_add(2)?)?;
    Some(u16::from_le_bytes([*s.first()?, *s.get(1)?]))
}
fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    let s = b.get(i..i.checked_add(4)?)?;
    Some(u32::from_le_bytes([*s.first()?, *s.get(1)?, *s.get(2)?, *s.get(3)?]))
}

/// `TextDecoder('utf-8').decode(bytes)`: a leading UTF-8 BOM is dropped, bad sequences become U+FFFD.
fn decode_utf8(bytes: &[u8]) -> String {
    let b = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    String::from_utf8_lossy(b).into_owned()
}

/// The entries of a zip by name (from the central directory): `{ name → { method, csize, usize, offset } }`, in the
/// order the names first appear (a repeated name replaces its value, as a JS Map does); None when not a zip.
pub fn zip_entries(bytes: &[u8]) -> Option<Vec<(String, ZipEntry)>> {
    let len = bytes.len();
    if len < 22 {
        return None;
    }
    let start = len.saturating_sub(22);
    let lower = len.saturating_sub(22usize.saturating_add(65535));
    let mut i = start;
    let mut e: Option<usize> = None;
    loop {
        if u32_at(bytes, i) == Some(0x0605_4b50) {
            e = Some(i);
            break;
        }
        if i <= lower {
            break;
        }
        i = i.saturating_sub(1);
    }
    let e = e?;
    let count = usize::from(u16_at(bytes, e.checked_add(10)?)?);
    let mut p = u64::from(u32_at(bytes, e.checked_add(16)?)?);
    let len64 = u64::try_from(len).ok()?;
    let mut out: Vec<(String, ZipEntry)> = Vec::new();
    for _ in 0..count {
        if p.checked_add(46)? > len64 {
            break;
        }
        let pu = usize::try_from(p).ok()?;
        if u32_at(bytes, pu)? != 0x0201_4b50 {
            return None;
        }
        let g16 = |delta: u64| -> Option<u16> { u16_at(bytes, usize::try_from(p.checked_add(delta)?).ok()?) };
        let g32 = |delta: u64| -> Option<u32> { u32_at(bytes, usize::try_from(p.checked_add(delta)?).ok()?) };
        let method = g16(10)?;
        let csize = g32(20)?;
        let usize_ = g32(24)?;
        let nl = usize::from(g16(28)?);
        let xl = usize::from(g16(30)?);
        let cl = usize::from(g16(32)?);
        let off = g32(42)?;
        let name_start = usize::try_from(p.checked_add(46)?).ok()?;
        let name_end = name_start.saturating_add(nl).min(len);
        let name = decode_utf8(bytes.get(name_start..name_end).unwrap_or(&[]));
        p = p.checked_add(46 + u64::try_from(nl).ok()? + u64::try_from(xl).ok()? + u64::try_from(cl).ok()?)?;
        let entry = ZipEntry { method, csize, usize_, offset: off };
        match out.iter().position(|(n, _)| *n == name) {
            Some(k) => {
                if let Some(slot) = out.get_mut(k) {
                    slot.1 = entry;
                }
            }
            None => out.push((name, entry)),
        }
    }
    Some(out)
}

fn find_entry<'a>(ents: &'a [(String, ZipEntry)], name: &str) -> Option<&'a ZipEntry> {
    ents.iter().find(|(n, _)| n == name).map(|(_, e)| e)
}

/// `entryText(bytes, ent)`: an entry's text; errors are the JS codes `big`, `zip`, `unsupported`.
fn entry_text(bytes: &[u8], ent: &ZipEntry) -> Result<String, &'static str> {
    if u64::from(ent.usize_) > u64::try_from(XLSX_ENTRY).unwrap_or(u64::MAX) {
        return Err("big");
    }
    let offset = usize::try_from(ent.offset).map_err(|_| "zip")?;
    let end30 = offset.checked_add(30).ok_or("zip")?;
    if end30 > bytes.len() || u32_at(bytes, offset) != Some(0x0403_4b50) {
        return Err("zip");
    }
    let nl = usize::from(u16_at(bytes, offset.checked_add(26).ok_or("zip")?).ok_or("zip")?);
    let xl = usize::from(u16_at(bytes, offset.checked_add(28).ok_or("zip")?).ok_or("zip")?);
    let start = end30.checked_add(nl).ok_or("zip")?.checked_add(xl).ok_or("zip")?;
    let csize = usize::try_from(ent.csize).map_err(|_| "zip")?;
    let end = start.saturating_add(csize).min(bytes.len());
    let body = if start <= end { bytes.get(start..end).unwrap_or(&[]) } else { &[] };
    match ent.method {
        0 => Ok(decode_utf8(body)),
        8 => match miniz_oxide::inflate::decompress_to_vec_with_limit(body, XLSX_ENTRY) {
            Ok(data) => Ok(decode_utf8(&data)),
            Err(e) if matches!(e.status, miniz_oxide::inflate::TINFLStatus::HasMoreOutput) => Err("big"),
            Err(_) => Err("zip"),
        },
        _ => Err("unsupported"),
    }
}

/// `unxml(s)`: the five named XML entities and numeric character references (`&#x…;`, `&#…;`), case-insensitively;
/// a reference to code point 0 or above U+10FFFF becomes nothing.
fn unxml(s: &str) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while let Some(rel) = s.get(i..).and_then(|r| r.find('&')) {
        let amp = i.saturating_add(rel);
        if let Some(before) = s.get(i..amp) {
            out.push_str(before);
        }
        let tail = s.get(amp..).unwrap_or("");
        match decode_entity(tail) {
            Some((ch, used)) => {
                if let Some(c) = ch {
                    out.push(c);
                }
                i = amp.saturating_add(used);
            }
            None => {
                out.push('&');
                i = amp.saturating_add(1);
            }
        }
    }
    if let Some(rest) = s.get(i..) {
        out.push_str(rest);
    }
    out
}

/// Decode one entity at the start of `tail` (which begins with `&`): → (the character or None when it is dropped, the
/// bytes of the whole entity). None when `tail` does not start with an entity the JS regex matches.
fn decode_entity(tail: &str) -> Option<(Option<char>, usize)> {
    let body = tail.strip_prefix('&')?;
    if let Some(rest) = body.strip_prefix('#') {
        let (hex, digits) = match rest.chars().next() {
            Some('x') | Some('X') => (true, rest.get(1..)?),
            _ => (false, rest),
        };
        let ok_len = |c: char| if hex { c.is_ascii_hexdigit() } else { c.is_ascii_digit() };
        let n = digits.chars().take_while(|c| ok_len(*c)).count();
        if n == 0 {
            return None;
        }
        let rest_after = digits.get(n..)?;
        let after_semi = rest_after.strip_prefix(';')?;
        let num_text = digits.get(..n)?;
        let radix: u32 = if hex { 16 } else { 10 };
        let mut cp: u64 = 0;
        for c in num_text.chars() {
            let d = c.to_digit(radix).map(u64::from).unwrap_or(u64::MAX / 32);
            cp = cp.saturating_mul(u64::from(radix)).saturating_add(d);
            if cp >= 0x11_0000 {
                cp = 0x11_0000;
                break;
            }
        }
        let ch = if cp > 0 && cp < 0x11_0000 { u32::try_from(cp).ok().and_then(char::from_u32) } else { None };
        let used = tail.len().saturating_sub(after_semi.len());
        return Some((ch, used));
    }
    for (name, ch) in [("lt", '<'), ("gt", '>'), ("amp", '&'), ("quot", '"'), ("apos", '\'')] {
        if body.len() > name.len()
            && body.get(..name.len()).is_some_and(|p| p.eq_ignore_ascii_case(name))
            && body.get(name.len()..).is_some_and(|r| r.starts_with(';'))
        {
            let used = 1usize.saturating_add(name.len()).saturating_add(1);
            return Some((Some(ch), used));
        }
    }
    None
}

/// `\b` after a tag name: the next byte is not an ASCII word character (`[A-Za-z0-9_]`).
fn boundary_ok(s: &str, after: usize) -> bool {
    match s.as_bytes().get(after) {
        None => true,
        Some(b) => !(b.is_ascii_alphanumeric() || *b == b'_'),
    }
}

/// Find the byte index of `<name` at or after `from` with the regex's word boundary after the name.
fn find_open(s: &str, from: usize, name: &str) -> Option<usize> {
    let needle = format!("<{name}");
    let mut search = from;
    loop {
        let rel = s.get(search..)?.find(&needle)?;
        let idx = search.checked_add(rel)?;
        let after = idx.checked_add(needle.len())?;
        if boundary_ok(s, after) {
            return Some(idx);
        }
        search = idx.checked_add(1)?;
        if search > s.len() {
            return None;
        }
    }
}

/// `find_open` for `rPh` (the regex's case is kept: `rPh`).
fn strip_rph(s: &str) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    loop {
        let Some(start) = find_open(s, i, "rPh") else {
            if let Some(rest) = s.get(i..) {
                out.push_str(rest);
            }
            break;
        };
        if let Some(before) = s.get(i..start) {
            out.push_str(before);
        }
        let after = start.checked_add(4).unwrap_or(s.len()).min(s.len());
        let rest = s.get(after..).unwrap_or("");
        match rest.find("</rPh>") {
            Some(rel) => {
                i = after.saturating_add(rel).saturating_add(6);
            }
            None => {
                if let Some(tail) = s.get(start..) {
                    out.push_str(tail);
                }
                break;
            }
        }
    }
    out
}

/// `textOf(xml)`: every `<t>…</t>` text (rich-text runs joined; `<rPh>` phonetic runs left out), entities decoded.
fn text_of(xml: &str) -> String {
    let s = strip_rph(xml);
    let mut out = String::new();
    let mut i = 0usize;
    loop {
        let Some(start) = find_open(&s, i, "t") else { break };
        let after = start.checked_add(2).unwrap_or(s.len()).min(s.len());
        let Some(gt_rel) = s.get(after..).and_then(|r| r.find('>')) else { break };
        let content_start = after.saturating_add(gt_rel).saturating_add(1);
        let Some(body) = s.get(content_start..) else { break };
        let Some(close) = body.find("</t>") else { break };
        if let Some(text) = body.get(..close) {
            out.push_str(&unxml(text));
        }
        i = content_start.saturating_add(close).saturating_add(4);
        if i > s.len() {
            break;
        }
    }
    out
}

/// A matched element: its attributes, its inner text (None for a self-closed tag), and where the match ends.
struct Paired<'a> {
    attrs: &'a str,
    content: Option<&'a str>,
    end: usize,
}

/// `<name\b([^>]*?)(?:\/>|>([\s\S]*?)<\/name>)` (with `allow_self`), or the same paired form without the `/>`
/// alternative for `<si …>…</si>`.
fn find_paired<'a>(s: &'a str, from: usize, name: &str, allow_self: bool) -> Option<Paired<'a>> {
    let mut search = from;
    loop {
        let start = find_open(s, search, name)?;
        let name_end = start.checked_add(1)?.checked_add(name.len())?;
        let rest = s.get(name_end..)?;
        let Some(gt_rel) = rest.find('>') else {
            search = start.checked_add(1)?;
            if search > s.len() {
                return None;
            }
            continue;
        };
        let gt = name_end.checked_add(gt_rel)?;
        if allow_self && gt > name_end && s.as_bytes().get(gt.checked_sub(1)?) == Some(&b'/') {
            let attrs = s.get(name_end..gt.checked_sub(1)?)?;
            return Some(Paired { attrs, content: None, end: gt.checked_add(1)? });
        }
        let attrs = s.get(name_end..gt)?;
        let closing = format!("</{name}>");
        let after = s.get(gt.checked_add(1)?..)?;
        if let Some(rel) = after.find(&closing) {
            let cstart = gt.checked_add(1)?;
            let cend = cstart.checked_add(rel)?;
            let content = s.get(cstart..cend)?;
            let end = cend.checked_add(closing.len())?;
            return Some(Paired { attrs, content: Some(content), end });
        }
        search = start.checked_add(1)?;
        if search > s.len() {
            return None;
        }
    }
}

/// `/<name\b[^>]*>/` twice: the whole tag and its attributes, from `from`; advances past a failed candidate.
fn next_simple_tag<'a>(s: &'a str, from: usize, name: &str) -> Option<(usize, &'a str, &'a str, usize)> {
    let mut search = from;
    loop {
        let start = find_open(s, search, name)?;
        let name_end = start.checked_add(1)?.checked_add(name.len())?;
        let rest = s.get(name_end..)?;
        let Some(gt_rel) = rest.find('>') else {
            search = start.checked_add(1)?;
            if search > s.len() {
                return None;
            }
            continue;
        };
        let gt = name_end.checked_add(gt_rel)?;
        let attrs = s.get(name_end..gt)?;
        let tag = s.get(start..gt.checked_add(1)?)?;
        return Some((start, attrs, tag, gt.checked_add(1)?));
    }
}

fn word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Find `key="` at or after `from`, with a word boundary before the key when `boundary` is set.
fn find_key(s: &str, from: usize, key: &str, boundary: bool) -> Option<usize> {
    let pat = format!("{key}=\"");
    let mut search = from;
    loop {
        let rel = s.get(search..)?.find(&pat)?;
        let idx = search.checked_add(rel)?;
        let b_ok = if !boundary {
            true
        } else {
            match idx.checked_sub(1).and_then(|p| s.as_bytes().get(p)) {
                None => true,
                Some(b) => !word_byte(*b),
            }
        };
        if b_ok {
            return Some(idx);
        }
        search = idx.checked_add(1)?;
        if search > s.len() {
            return None;
        }
    }
}

/// `/key="([^"]+)"/` (a non-empty value; an empty occurrence is skipped, as the regex engine would).
fn attr_plus(tag: &str, key: &str) -> Option<String> {
    let mut from = 0usize;
    loop {
        let idx = find_key(tag, from, key, false)?;
        let vstart = idx.checked_add(key.len())?.checked_add(2)?;
        let rest = tag.get(vstart..)?;
        if let Some(q) = rest.find('"') {
            if q > 0 {
                return rest.get(..q).map(str::to_string);
            }
        }
        from = idx.checked_add(1)?;
        if from > tag.len() {
            return None;
        }
    }
}

/// `/key="([^"]*)"/` (the value may be empty).
fn attr_star(tag: &str, key: &str) -> Option<String> {
    let idx = find_key(tag, 0, key, false)?;
    let vstart = idx.checked_add(key.len())?.checked_add(2)?;
    let rest = tag.get(vstart..)?;
    let q = rest.find('"')?;
    rest.get(..q).map(str::to_string)
}

/// `/\bkey="(\d+)"/`: the digits of an integer attribute (None when absent or not all digits).
fn attr_digits(tag: &str, key: &str) -> Option<String> {
    let mut from = 0usize;
    loop {
        let idx = find_key(tag, from, key, true)?;
        let vstart = idx.checked_add(key.len())?.checked_add(2)?;
        let rest = tag.get(vstart..)?;
        if let Some(q) = rest.find('"') {
            if let Some(val) = rest.get(..q)
                && !val.is_empty()
                && val.bytes().all(|b| b.is_ascii_digit())
            {
                return Some(val.to_string());
            }
        }
        from = idx.checked_add(1)?;
        if from > tag.len() {
            return None;
        }
    }
}

/// `/\bkey="(\w+)"/`.
fn attr_word(tag: &str, key: &str) -> Option<String> {
    let mut from = 0usize;
    loop {
        let idx = find_key(tag, from, key, true)?;
        let vstart = idx.checked_add(key.len())?.checked_add(2)?;
        let rest = tag.get(vstart..)?;
        if let Some(q) = rest.find('"') {
            if let Some(val) = rest.get(..q)
                && !val.is_empty()
                && val.bytes().all(word_byte)
            {
                return Some(val.to_string());
            }
        }
        from = idx.checked_add(1)?;
        if from > tag.len() {
            return None;
        }
    }
}

/// `/\br="([A-Z]+\d+)"/i`: a cell reference.
fn attr_ref(tag: &str) -> Option<String> {
    let mut from = 0usize;
    loop {
        let idx = find_key(tag, from, "r", true)?;
        let vstart = idx.checked_add(3)?;
        let rest = tag.get(vstart..)?;
        if let Some(q) = rest.find('"') {
            if let Some(val) = rest.get(..q)
                && cell_ref_ok(val)
            {
                return Some(val.to_string());
            }
        }
        from = idx.checked_add(1)?;
        if from > tag.len() {
            return None;
        }
    }
}

fn cell_ref_ok(v: &str) -> bool {
    let mut it = v.bytes();
    let mut letters = 0usize;
    let mut digits = 0usize;
    while let Some(b) = it.next() {
        if b.is_ascii_alphabetic() {
            if digits > 0 {
                return false;
            }
            letters = letters.saturating_add(1);
        } else if b.is_ascii_digit() {
            digits = digits.saturating_add(1);
        } else {
            return false;
        }
    }
    letters > 0 && digits > 0
}

/// `colIndex(ref)`: the zero-based column of a cell reference (`A` → 0, `AA` → 26); -1 without letters.
fn col_index(at: &str) -> i64 {
    let mut n: u64 = 0;
    let mut any = false;
    for b in at.bytes() {
        if b.is_ascii_alphabetic() {
            any = true;
            let up = b.to_ascii_uppercase();
            let d = u64::from(up).saturating_sub(64);
            n = n.saturating_mul(26).saturating_add(d);
        } else {
            break;
        }
    }
    if !any {
        return -1;
    }
    i64::try_from(n.saturating_sub(1)).unwrap_or(i64::MAX)
}

/// `Id="<sanitized rid>"` as the JS `new RegExp` tests it: `.` matches any character except a line terminator.
fn id_pattern_matches(tag: &str, pat: &str) -> bool {
    let prefix = "Id=\"";
    let mut from = 0usize;
    loop {
        let Some(rel) = tag.get(from..).and_then(|r| r.find(prefix)) else { return false };
        let idx = from.saturating_add(rel);
        let vstart = idx.saturating_add(prefix.len());
        let mut tail = tag.get(vstart..).unwrap_or("");
        let mut ok = true;
        for pc in pat.chars() {
            let Some(c) = tail.chars().next() else {
                ok = false;
                break;
            };
            if pc == '.' {
                if matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
                    ok = false;
                    break;
                }
            } else if c != pc {
                ok = false;
                break;
            }
            tail = tail.get(c.len_utf8()..).unwrap_or("");
        }
        if ok && tail.starts_with('"') {
            return true;
        }
        from = idx.saturating_add(1);
        if from > tag.len() {
            return false;
        }
    }
}

/// `/<v>([\s\S]*?)<\/v>/`: the cached value text of a cell.
fn first_v(body: &str) -> Option<&str> {
    let start = body.find("<v>")?.checked_add(3)?;
    let rest = body.get(start..)?;
    let end = rest.find("</v>")?;
    rest.get(..end)
}

/// `shared[+raw] ?? ''`: a shared-string index written as a JS number.
fn shared_at(shared: &[String], raw: &str) -> String {
    let num = jv::to_number(Some(&Value::String(raw.to_string())));
    if !num.is_finite() || num < 0.0 || num.fract() != 0.0 {
        return String::new();
    }
    if num >= shared.len() as f64 {
        return String::new();
    }
    f64_to_usize(num).and_then(|i| shared.get(i).cloned()).unwrap_or_default()
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn f64_to_usize(x: f64) -> Option<usize> {
    if !x.is_finite() || x < 0.0 || x.fract() != 0.0 {
        return None;
    }
    if x >= usize::MAX as f64 {
        return None;
    }
    Some(x as usize)
}

fn fail(code: &str, error: &str) -> Value {
    json!({ "ok": false, "code": code, "error": error })
}

/// A thrown error from `entryText` (a code, with the JS catch's wording).
fn caught(code: &str) -> Value {
    let error = if code == "big" { "The workbook is too large to read." } else { "This is not a readable Excel (.xlsx) workbook." };
    fail(code, error)
}

/// `await readXlsxRows(bytes)` → `{ ok: true, rows: [[string…]…], sheet }` or `{ ok: false, code, error }`.
pub fn read_xlsx_rows(bytes: &[u8]) -> Value {
    let Some(ents) = zip_entries(bytes) else {
        return fail("zip", "This is not an Excel (.xlsx) workbook.");
    };
    let Some(wb_ent) = find_entry(&ents, "xl/workbook.xml") else {
        return fail("zip", "This is not an Excel (.xlsx) workbook.");
    };
    let wb = match entry_text(bytes, wb_ent) {
        Ok(x) => x,
        Err(c) => return caught(c),
    };
    let rels = match find_entry(&ents, "xl/_rels/workbook.xml.rels") {
        Some(e) => match entry_text(bytes, e) {
            Ok(x) => x,
            Err(c) => return caught(c),
        },
        None => String::new(),
    };
    let first = next_simple_tag(&wb, 0, "sheet");
    let rid = first.and_then(|(_, _, tag, _)| attr_plus(tag, "r:id"));
    let sheet_name = first.and_then(|(_, _, tag, _)| attr_star(tag, "name"));
    let mut target: Option<String> = None;
    if let Some(rid) = rid {
        let pat: String = rid.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.' || *c == '-').collect();
        let mut search = 0usize;
        while let Some((_, _, tag, end)) = next_simple_tag(&rels, search, "Relationship") {
            search = end;
            if id_pattern_matches(tag, &pat) {
                target = attr_plus(tag, "Target");
            }
        }
    }
    let default_path = "xl/worksheets/sheet1.xml";
    let mut path = match &target {
        Some(t) if !t.is_empty() => match t.strip_prefix('/') {
            Some(stripped) => stripped.to_string(),
            None => format!("xl/{}", t.strip_prefix("./").unwrap_or(t)),
        },
        _ => default_path.to_string(),
    };
    if find_entry(&ents, &path).is_none() {
        path = default_path.to_string();
    }
    let Some(sheet_ent) = find_entry(&ents, &path) else {
        return fail("sheet", "The workbook has no worksheet.");
    };
    let mut shared: Vec<String> = Vec::new();
    if let Some(sst_ent) = find_entry(&ents, "xl/sharedStrings.xml") {
        let sst = match entry_text(bytes, sst_ent) {
            Ok(x) => x,
            Err(c) => return caught(c),
        };
        let mut search = 0usize;
        while let Some(p) = find_paired(&sst, search, "si", false) {
            search = p.end;
            shared.push(text_of(p.content.unwrap_or("")));
            if shared.len() > XLSX_CELLS {
                break;
            }
        }
    }
    let xml = match entry_text(bytes, sheet_ent) {
        Ok(x) => x,
        Err(c) => return caught(c),
    };
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cells: usize = 0;
    let mut search = 0usize;
    while let Some(rm) = find_paired(&xml, search, "row", true) {
        search = rm.end;
        let rn = match attr_digits(rm.attrs, "r") {
            Some(d) => match d.parse::<u64>() {
                Ok(v) => {
                    if v == 0 {
                        continue;
                    }
                    let rn = usize::try_from(v.saturating_sub(1)).unwrap_or(usize::MAX);
                    if rn >= XLSX_ROWS {
                        continue;
                    }
                    rn
                }
                Err(_) => continue,
            },
            None => {
                let rn = rows.len();
                if rn >= XLSX_ROWS {
                    continue;
                }
                rn
            }
        };
        let content = rm.content.unwrap_or("");
        let mut row: Vec<String> = Vec::new();
        let mut csearch = 0usize;
        while let Some(cm) = find_paired(content, csearch, "c", true) {
            csearch = cm.end;
            cells = cells.saturating_add(1);
            if cells > XLSX_CELLS {
                return fail("big", "The sheet is too large to read.");
            }
            let at = attr_ref(cm.attrs);
            let ty = attr_word(cm.attrs, "t");
            let ci: i64 = match &at {
                Some(a) => col_index(a),
                None => i64::try_from(row.len()).unwrap_or(i64::MAX),
            };
            if ci < 0 || ci >= i64::try_from(XLSX_COLS).unwrap_or(i64::MAX) {
                continue;
            }
            let Some(ci) = usize::try_from(ci).ok() else { continue };
            if ci >= XLSX_COLS {
                continue;
            }
            let body = cm.content.unwrap_or("");
            let mut val = String::new();
            if ty.as_deref() == Some("inlineStr") {
                val = text_of(body);
            } else if let Some(raw) = first_v(body) {
                val = match ty.as_deref() {
                    Some("s") => shared_at(&shared, raw),
                    Some("b") => {
                        if raw == "1" {
                            "TRUE".to_string()
                        } else {
                            "FALSE".to_string()
                        }
                    }
                    _ => unxml(raw),
                };
            }
            if ci >= row.len() {
                row.resize(ci.saturating_add(1), String::new());
            }
            if let Some(slot) = row.get_mut(ci) {
                *slot = val;
            }
        }
        if rows.len() <= rn {
            rows.resize_with(rn.saturating_add(1), Vec::new);
        }
        if let Some(slot) = rows.get_mut(rn) {
            *slot = row;
        }
    }
    if !rows.iter().any(|r| r.iter().any(|c| !c.is_empty())) {
        return fail("empty", "The first sheet is empty.");
    }
    let sheet = match &sheet_name {
        Some(n) if !n.is_empty() => unxml(n),
        _ => String::new(),
    };
    json!({ "ok": true, "rows": rows, "sheet": sheet })
}
