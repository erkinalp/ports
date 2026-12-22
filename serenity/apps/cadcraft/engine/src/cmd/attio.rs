//! ATTOUT and ATTIN of CadCraft 0.16.0 (`attio.js` and its two commands in `commands.js`, MW.1108): the attribute
//! values of block references out to a text file, one line per block, and back in by handle.
//!
//! ```text
//! att_out_text(doc, ids)   the text: HANDLE <TAB> BLOCKNAME <TAB> TAG ..., then a line per reference with a variable
//!                          attribute; `<>` where a block has not the tag; tab, line break and backslash in a value are
//!                          written \t, \n, \\; CRLF line ends and a byte order mark. A reference with no handle is given
//!                          one (in the change "ATTOUT"); handles that exist are never changed
//! parse_table(text)        the rows of a tab file or a comma file (told from the first line)
//! att_in_plan(doc, text)   what the file would change, and what it cannot (changes nothing)
//! att_in_apply(doc, plan)  the values set, all in the change the caller opens ("ATTIN")
//! ```
//!
//! The file is plain text: no value is ever evaluated. The handle is the object's `handle` key (a reference keeps it as
//! it is read; this port's DXF and DWG readers do not set it, so ATTOUT gives every reference its own on the first
//! run). Not here: the reference's `doc.blockEdit` map, which this port has no counterpart of.

use std::collections::{HashMap, HashSet};

use cc_cad::entity::{Entity, Geo};
use cc_cad::{Doc, DocError, MODEL, SpaceId, js};
use cc_cad_geom::geom::norm_tag;
use serde_json::Value;

use crate::cmd::block::one_line;
use crate::cmd::inquiry::attr_rows;
use crate::engine::{Ctx, Opts, Pick, PickedFile, R, Reply};
use crate::prompt::Kind;

/// The largest file ATTIN reads (`ATTIN_MAX_BYTES`).
pub const ATTIN_MAX_BYTES: usize = 20 * 1024 * 1024;
/// What a block without the tag leaves (`NONE`).
pub const NONE: &str = "<>";

/// `esc`: backslash, tab and line breaks written as \\, \t and \n.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\r' => {
                if it.peek() == Some(&'\n') {
                    it.next();
                }
                out.push_str("\\n");
            }
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out
}

/// `unesc`: \t, \n and \\ read back; any other backslash stays.
fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.peek() {
                Some('t') => {
                    out.push('\t');
                    it.next();
                    continue;
                }
                Some('n') => {
                    out.push('\n');
                    it.next();
                    continue;
                }
                Some('\\') => {
                    out.push('\\');
                    it.next();
                    continue;
                }
                _ => {}
            }
        }
        out.push(c);
    }
    out
}

/// `hkey`: a handle as it is compared (trimmed, upper case, leading zeros dropped but one character).
fn hkey(h: &str) -> String {
    let t = js::trim(h).to_uppercase();
    let rest = t.trim_start_matches('0');
    if rest.is_empty() && !t.is_empty() { t.chars().last().map(String::from).unwrap_or_default() } else { rest.to_string() }
}

fn handle_of(e: &Entity) -> Option<&str> {
    e.extra.get("handle").and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// Every space of the drawing: the model and each sheet (`spaces`).
fn spaces(doc: &Doc) -> Vec<SpaceId> {
    let mut v = vec![MODEL];
    v.extend(doc.layouts.iter().map(|l| l.space));
    v
}

/// `allHandles`: the handle numbers the drawing has (hex, 1 to 12 digits), in every space and every block.
fn all_handles(doc: &Doc) -> HashSet<u64> {
    let mut set = HashSet::new();
    let mut take = |e: &Entity| {
        if let Some(h) = handle_of(e).filter(|h| h.len() <= 12 && h.chars().all(|c| c.is_ascii_hexdigit()))
            && let Ok(n) = u64::from_str_radix(h, 16)
        {
            set.insert(n);
        }
    };
    for s in spaces(doc) {
        doc.space_entities(s).for_each(&mut take);
    }
    for b in doc.blocks.values() {
        b.entities.iter().for_each(&mut take);
    }
    set
}

/// `allocator`: the next free handles, above every handle the drawing has.
fn allocator(doc: &Doc) -> impl FnMut() -> String + use<> {
    let mut used = all_handles(doc);
    let top = used.iter().copied().max().unwrap_or(0);
    let mut seed = top.max(0xFFFF).saturating_add(1);
    move || {
        while used.contains(&seed) {
            seed = seed.saturating_add(1);
        }
        used.insert(seed);
        let h = format!("{seed:X}");
        seed = seed.saturating_add(1);
        h
    }
}

/// `isRef`: a reference to a named block that is not a dimension's.
fn is_ref(e: &Entity) -> bool {
    matches!(&e.geo, Geo::Insert(i) if !i.block.is_empty() && !i.block.starts_with('*')) && !js::truthy(e.extra.get("dim"))
}

/// A reference to write: the entity and the values of its variable attributes (tag, value; in order).
struct Out {
    e: Entity,
    vals: Vec<(String, String)>,
}

/// `refsToWrite`: the block references to write, with the variable attributes each has.
fn refs_to_write(doc: &Doc, ids: Option<&[u64]>) -> Vec<Out> {
    let list: Vec<Entity> = match ids {
        Some(ids) => ids.iter().filter_map(|id| doc.get(*id).cloned()).collect(),
        None => doc.all(),
    };
    let mut out = Vec::new();
    for e in list {
        if !is_ref(&e) {
            continue;
        }
        let Geo::Insert(ins) = &e.geo else { continue };
        let blk = doc.blocks.get(&ins.block);
        if blk.is_some_and(|b| js::truthy(b.xref.as_ref())) {
            continue;
        }
        let mut vals: Vec<(String, String)> = Vec::new();
        for r in attr_rows(&e, blk).into_iter().filter(|r| !r.constant) {
            match vals.iter_mut().find(|(t, _)| *t == r.tag) {
                Some(slot) => slot.1 = r.value,
                None => vals.push((r.tag, r.value)),
            }
        }
        if !vals.is_empty() {
            out.push(Out { e, vals });
        }
    }
    out
}

/// `attOutText(doc, ids)`: the text of the file. `ids` = None writes every reference of the open space. A reference
/// without a handle is given one, inside the change "ATTOUT".
pub fn att_out_text(doc: &mut Doc, ids: Option<&[u64]>) -> Result<String, DocError> {
    let mut refs = refs_to_write(doc, ids);
    if refs.iter().any(|r| handle_of(&r.e).is_none()) {
        let mut next = allocator(doc);
        let space = doc.space;
        let mut given: Vec<(u64, Entity)> = Vec::new();
        for r in refs.iter_mut().filter(|r| handle_of(&r.e).is_none()) {
            r.e.extra.insert("handle".into(), Value::String(next()));
            if let Some(id) = r.e.id {
                given.push((id, r.e.clone()));
            }
        }
        doc.change("ATTOUT", |d| {
            for (id, e) in given {
                d.replace_in(id, e, space)?;
            }
            Ok(())
        })?;
    }
    let mut tags: Vec<String> = Vec::new();
    for r in &refs {
        for (t, _) in &r.vals {
            if !tags.contains(t) {
                tags.push(t.clone());
            }
        }
    }
    let head: Vec<String> = ["HANDLE", "BLOCKNAME"].iter().map(|s| s.to_string()).chain(tags.iter().cloned()).map(|s| esc(&s)).collect();
    let mut lines = vec![head.join("\t")];
    for r in &refs {
        let block = match &r.e.geo {
            Geo::Insert(i) => i.block.clone(),
            _ => String::new(),
        };
        let mut cells = vec![handle_of(&r.e).unwrap_or("").to_string(), block];
        for t in &tags {
            cells.push(r.vals.iter().find(|(k, _)| k == t).map_or_else(|| NONE.to_string(), |(_, v)| esc(v)));
        }
        lines.push(cells.join("\t"));
    }
    Ok(format!("\u{feff}{}\r\n", lines.join("\r\n")))
}

/// A row of the file: the 1-based line it starts on and its cells.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub line: usize,
    pub cells: Vec<String>,
}

/// Split at CRLF, LF or CR.
fn split_lines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let (mut start, mut i) = (0, 0);
    while let Some(&c) = b.get(i) {
        if c == b'\n' || c == b'\r' {
            out.push(s.get(start..i).unwrap_or(""));
            if c == b'\r' && b.get(i.saturating_add(1)) == Some(&b'\n') {
                i = i.saturating_add(1);
            }
            start = i.saturating_add(1);
        }
        i = i.saturating_add(1);
    }
    out.push(s.get(start..).unwrap_or(""));
    out
}

/// `parseTable(text)`: rows of cells from a tab file or a comma file.
pub fn parse_table(text: &str) -> Vec<Row> {
    let s = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first = split_lines(s).first().copied().unwrap_or("");
    let comma = !first.contains('\t') && first.contains(',');
    let mut rows = Vec::new();
    if !comma {
        for (i, ln) in split_lines(s).into_iter().enumerate() {
            if !ln.is_empty() {
                rows.push(Row { line: i.saturating_add(1), cells: ln.split('\t').map(unesc).collect() });
            }
        }
        return rows;
    }
    let chars: Vec<char> = s.chars().collect();
    let (mut cells, mut cur): (Vec<String>, String) = (Vec::new(), String::new());
    let (mut q, mut line, mut start, mut any) = (false, 1usize, 1usize, false);
    let mut i = 0;
    let end_row = |cells: &mut Vec<String>, cur: &mut String, any: &mut bool, start: usize, rows: &mut Vec<Row>| {
        cells.push(std::mem::take(cur));
        if *any || cells.len() > 1 || cells.first().is_some_and(|c| !c.is_empty()) {
            rows.push(Row { line: start, cells: std::mem::take(cells) });
        } else {
            cells.clear();
        }
        *any = false;
    };
    while let Some(&c) = chars.get(i) {
        if q {
            if c == '"' {
                if chars.get(i.saturating_add(1)) == Some(&'"') {
                    cur.push('"');
                    i = i.saturating_add(1);
                } else {
                    q = false;
                }
            } else {
                if c == '\n' {
                    line = line.saturating_add(1);
                }
                cur.push(c);
            }
            i = i.saturating_add(1);
            continue;
        }
        if c == '"' && cur.is_empty() {
            q = true;
            any = true;
        } else if c == ',' {
            cells.push(std::mem::take(&mut cur));
            any = true;
        } else if c == '\r' || c == '\n' {
            if c == '\r' && chars.get(i.saturating_add(1)) == Some(&'\n') {
                i = i.saturating_add(1);
            }
            end_row(&mut cells, &mut cur, &mut any, start, &mut rows);
            line = line.saturating_add(1);
            start = line;
        } else {
            cur.push(c);
        }
        i = i.saturating_add(1);
    }
    if !cur.is_empty() || !cells.is_empty() {
        end_row(&mut cells, &mut cur, &mut any, start, &mut rows);
    }
    rows
}

/// One value the file changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub id: u64,
    pub space: SpaceId,
    pub handle: String,
    pub tag: String,
    pub from: String,
    pub to: String,
}

/// What a file would do (`attInPlan`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub changes: Vec<Change>,
    pub unchanged: usize,
    pub not_found: Vec<String>,
    pub unknown_tags: Vec<(String, String)>,
    pub locked: Vec<String>,
    /// handle, the block the file names, the block the drawing has
    pub wrong_block: Vec<(String, String, String)>,
    pub constants: usize,
    pub bad_lines: Vec<usize>,
}

/// `attInPlan(doc, text)`: changes nothing.
pub fn att_in_plan(doc: &Doc, text: &str) -> Plan {
    let mut plan = Plan::default();
    let rows = parse_table(text);
    let Some(first) = rows.first() else {
        plan.bad_lines.push(1);
        return plan;
    };
    let head: Vec<String> = first.cells.iter().map(|c| js::trim(c).to_string()).collect();
    if head.first().map(|h| hkey(h)).as_deref() != Some("HANDLE") {
        plan.bad_lines.push(first.line);
        return plan;
    }
    let has_name = head.get(1).is_some_and(|h| h.to_uppercase() == "BLOCKNAME");
    let from = if has_name { 2 } else { 1 };
    let tag_cols: Vec<(usize, String)> =
        head.iter().enumerate().filter(|(i, _)| *i >= from).map(|(i, h)| (i, norm_tag(h))).filter(|(_, t)| !t.is_empty()).collect();
    let mut by_handle: HashMap<String, (Entity, SpaceId)> = HashMap::new();
    for s in spaces(doc) {
        for e in doc.space_entities(s) {
            if matches!(e.geo, Geo::Insert(_))
                && let Some(h) = handle_of(e)
            {
                by_handle.insert(hkey(h), (e.clone(), s));
            }
        }
    }
    let mut seen: HashSet<u64> = HashSet::new();
    for row in rows.iter().skip(1) {
        if row.cells.len() != head.len() {
            plan.bad_lines.push(row.line);
            continue;
        }
        let handle = js::trim(row.cells.first().map_or("", String::as_str)).to_string();
        let Some((e, space)) = by_handle.get(&hkey(&handle)) else {
            plan.not_found.push(handle);
            continue;
        };
        let Geo::Insert(ins) = &e.geo else { continue };
        let id = e.id.unwrap_or(0);
        if !seen.insert(id) {
            plan.bad_lines.push(row.line);
            continue;
        }
        let blk = doc.blocks.get(&ins.block);
        let file_block = row.cells.get(1).map_or("", String::as_str);
        if has_name && !file_block.is_empty() && js::trim(file_block).to_uppercase() != ins.block.to_uppercase() {
            plan.wrong_block.push((handle, file_block.to_string(), ins.block.clone()));
            continue;
        }
        let lay_locked = doc.layers.get(e.layer_str()).is_some_and(|l| l.locked);
        if lay_locked || blk.is_some_and(|b| js::truthy(b.xref.as_ref())) {
            plan.locked.push(handle);
            continue;
        }
        let mut by_tag: HashMap<String, (String, bool)> = HashMap::new();
        for r in attr_rows(e, blk) {
            by_tag.insert(r.tag, (r.value, r.constant));
        }
        for (i, tag) in &tag_cols {
            let cell = row.cells.get(*i).map_or("", String::as_str);
            if cell == NONE {
                continue;
            }
            let Some((value, constant)) = by_tag.get(tag) else {
                plan.unknown_tags.push((handle.clone(), tag.clone()));
                continue;
            };
            if *constant {
                plan.constants = plan.constants.saturating_add(1);
                continue;
            }
            let to = one_line_cr(cell);
            if to == *value {
                plan.unchanged = plan.unchanged.saturating_add(1);
            } else {
                plan.changes.push(Change { id, space: *space, handle: handle.clone(), tag: tag.clone(), from: value.clone(), to });
            }
        }
    }
    plan
}

/// `String(cell).replace(/[\r\n]+/g, ' ')`
fn one_line_cr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_break = false;
    for c in s.chars() {
        if c == '\r' || c == '\n' {
            if !in_break {
                out.push(' ');
            }
            in_break = true;
        } else {
            in_break = false;
            out.push(c);
        }
    }
    out
}

/// `attInApply(doc, plan)`: sets the values the plan holds. The caller opens the change "ATTIN"; nothing is done when the
/// plan has no change. → how many values were set.
pub fn att_in_apply(doc: &mut Doc, plan: &Plan) -> Result<usize, DocError> {
    let mut n: usize = 0;
    for ch in &plan.changes {
        let Some(mut e) = doc.space_entities(ch.space).find(|e| e.id == Some(ch.id)).cloned() else { continue };
        let Geo::Insert(ins) = &mut e.geo else { continue };
        ins.attrs.get_or_insert_with(Default::default).insert(ch.tag.clone(), Value::String(one_line(&ch.to)));
        doc.replace_in(ch.id, e, ch.space)?;
        n = n.saturating_add(1);
    }
    Ok(n)
}

/// A name for the file: the drawing's name without its extension, no path characters, 120 characters at most.
pub fn out_name(meta_name: Option<&str>) -> String {
    let raw = meta_name.filter(|s| !s.is_empty()).unwrap_or("Drawing1");
    let stem = match raw.rfind('.') {
        Some(i) if i > 0 || raw.len() > 1 => raw.get(..i).unwrap_or(raw),
        _ => raw,
    };
    let mut clean = String::new();
    let mut in_bad = false;
    for c in stem.chars() {
        if "\\/:*?\"<>|".contains(c) {
            if !in_bad {
                clean.push('-');
            }
            in_bad = true;
        } else {
            in_bad = false;
            clean.push(c);
        }
    }
    let t: String = js::trim(&clean).chars().take(120).collect();
    format!("{t}-attributes.txt")
}

/// ATTOUT: pick the blocks (Enter = every block of the open space), write their attribute values to a text file.
pub async fn attout(c: Ctx) -> R {
    let pre: Vec<u64> = {
        let d = c.doc();
        let sel = c.sh().host.borrow().selection();
        sel.iter().copied().filter(|id| d.get(*id).is_some()).collect()
    };
    let ids: Option<Vec<u64>> = if pre.is_empty() {
        let set = c.select(Some(c.t("cmd.attout.select")), true).await?;
        if set.0.is_empty() { None } else { Some(set.0.clone()) }
    } else {
        Some(pre)
    };
    let had: HashSet<u64> =
        c.doc().entities().filter(|e| matches!(e.geo, Geo::Insert(_)) && handle_of(e).is_some()).filter_map(|e| e.id).collect();
    let text = c.change("ATTOUT", |d| att_out_text(d, ids.as_deref()))?;
    let rows = text.split("\r\n").count().saturating_sub(2);
    if rows < 1 {
        c.print(&c.t("cmd.attout.none"));
        return Ok(());
    }
    // A host that cannot save a file ends the command quietly, as LAYTRANS does: the reference prints
    // `tables.export.nohost`, a key no catalog file has, so it would print the bare key.
    if !c.sh().host.borrow().can_save_blob() {
        return Ok(());
    }
    let name = out_name(c.doc().meta.get("name").and_then(Value::as_str));
    c.sh().host.borrow_mut().save_blob(&name, text.as_bytes(), "text/plain;charset=utf-8");
    let numbered = c
        .doc()
        .entities()
        .filter(|e| matches!(e.geo, Geo::Insert(_)) && handle_of(e).is_some_and(|_| e.id.is_some_and(|i| !had.contains(&i))))
        .count();
    let mut line = c.tv("cmd.attout.done", &[("name", name), ("n", rows.to_string())]);
    if numbered > 0 {
        line.push(' ');
        line.push_str(&c.tv("cmd.attout.numbered", &[("n", numbered.to_string())]));
    }
    c.print(&line);
    Ok(())
}

/// ATTIN: pick a file written by ATTOUT (or edited in a spreadsheet) and set the values it holds, by handle.
pub async fn attin(c: Ctx) -> R {
    let picked = c.sh().host.borrow_mut().pick_text_file("ATTIN", ".txt,.csv,.tsv");
    let file: Option<PickedFile> = match picked {
        // The reference prints `tables.file.nohost`, which no catalog file has; this port ends quietly, as LAYTRANS does.
        Pick::Unsupported => return Ok(()),
        Pick::Now(f) => f,
        Pick::Later => match c.ask(Kind::File, "ATTIN".into(), Opts::default()).await? {
            Reply::Files(f) => f.into_iter().next(),
            _ => None,
        },
    };
    let Some(f) = file else { return Ok(()) };
    let too_big = || c.tv("cmd.attin.toobig", &[("mb", (ATTIN_MAX_BYTES / 1_048_576).to_string())]);
    if f.bytes.len() > ATTIN_MAX_BYTES.saturating_mul(3) {
        c.print(&too_big());
        return Ok(());
    }
    let text = String::from_utf8_lossy(&f.bytes).into_owned();
    if text.encode_utf16().nth(ATTIN_MAX_BYTES).is_some() {
        c.print(&too_big());
        return Ok(());
    }
    let plan = att_in_plan(&c.doc(), &text);
    let n = if plan.changes.is_empty() { 0 } else { c.change("ATTIN", |d| att_in_apply(d, &plan))? };
    let blocks = plan.changes.iter().map(|x| x.id).collect::<HashSet<_>>().len();
    c.print(&if n > 0 {
        c.tv("cmd.attin.done", &[("n", n.to_string()), ("blocks", blocks.to_string())])
    } else {
        c.t("cmd.attin.nothing")
    });
    let mut lines: Vec<String> = Vec::new();
    for h in &plan.not_found {
        lines.push(c.tv("cmd.attin.notfound", &[("handle", h.clone())]));
    }
    for (h, t) in &plan.unknown_tags {
        lines.push(c.tv("cmd.attin.unknowntag", &[("handle", h.clone()), ("tag", t.clone())]));
    }
    for h in &plan.locked {
        lines.push(c.tv("cmd.attin.locked", &[("handle", h.clone())]));
    }
    for (h, file, drawing) in &plan.wrong_block {
        lines.push(c.tv("cmd.attin.wrongblock", &[("handle", h.clone()), ("file", file.clone()), ("drawing", drawing.clone())]));
    }
    if plan.constants > 0 {
        lines.push(c.tv("cmd.attin.constants", &[("n", plan.constants.to_string())]));
    }
    if !plan.bad_lines.is_empty() {
        let list: Vec<String> = plan.bad_lines.iter().take(20).map(usize::to_string).collect();
        lines.push(c.tv("cmd.attin.badlines", &[("list", list.join(", "))]));
    }
    if !lines.is_empty() {
        c.print(&c.tv("cmd.attin.skipped", &[("n", lines.len().to_string())]));
        for l in lines.iter().take(30) {
            c.print(&format!("  {l}"));
        }
        if lines.len() > 30 {
            c.print(&format!("  … {}", lines.len().saturating_sub(30)));
        }
    }
    Ok(())
}
