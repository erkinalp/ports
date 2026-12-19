//! `bidsend.js` `packageSheetsPdf` — the sheets that hold a bid package's marks, with those marks drawn in, as one PDF
//! (TakeoffCraft 0.7 LC.13 B4 / B6). A drawing (DWG/DXF) is drawn as a PDF first (`cadSheetsPdf`) in the JS; here CAD
//! files are skipped until that port — the PDF path is complete.
//!
//!   package_sheets_pdf(files, state, item_ids, legend) → Some(Sheets { bytes, pages }), or None when no mark of the
//!   package is on any sheet. Each file with marks is redrawn with them (pdfmarks) and only the marked pages are kept.
//!   merge_pages(sources) → one PDF of the picked pages of each source (pdf-lib's copyPages): every object a picked
//!   page reaches is copied with a fresh number and its references remapped; streams keep their bytes and filters; a
//!   page's /Parent becomes the new Pages node. A page that inherits its MediaBox or Resources from its Pages node
//!   keeps nothing of that: the marked pages the app produces carry their own entries.

use crate::pdfmarks::pdf_with_marks;
use crate::pdfw::{PO, Writer, hex_string, id_parts, name_bytes, read_trailer, stream_obj, write};
use hayro::hayro_interpret::hayro_syntax::Pdf;
use hayro::hayro_interpret::hayro_syntax::object::{Dict, MaybeRef, Object, ObjectIdentifier};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// The merged sheets PDF: the bytes and how many pages went in.
#[derive(Debug, Clone)]
pub struct Sheets {
    pub bytes: Vec<u8>,
    pub pages: usize,
}

/// A file offered to the package (the JS input `files: [{ hash, name, bytes, kind?, cad? }]`); `kind` is "pdf" or "cad".
/// A drawing carries its open set (`cadset::build_set`) instead of PDF bytes; `cad_sheets_pdf` draws its sheets first.
#[derive(Debug, Clone)]
pub struct SheetsFile {
    pub hash: String,
    pub bytes: Vec<u8>,
    pub kind: String,
    pub cad: Option<Value>,
}

impl SheetsFile {
    /// A PDF file.
    pub fn pdf(hash: &str, bytes: Vec<u8>) -> SheetsFile {
        SheetsFile { hash: hash.to_string(), bytes, kind: "pdf".to_string(), cad: None }
    }
    /// A drawing (DWG/DXF) as its open sheet set.
    pub fn cad(hash: &str, set: Value) -> SheetsFile {
        SheetsFile { hash: hash.to_string(), bytes: Vec::new(), kind: "cad".to_string(), cad: Some(set) }
    }
}

type Id = (i32, i32);
type IdMap = HashMap<Id, u32>;

fn collect_refs(v: &MaybeRef<Object<'_>>, out: &mut Vec<Id>, depth: u32) {
    if depth > 64 {
        return;
    }
    match v {
        MaybeRef::Ref(r) => out.push((r.obj_number, r.gen_number)),
        MaybeRef::NotRef(o) => collect_obj(o, out, depth.saturating_add(1)),
    }
}

fn collect_dict(d: &Dict<'_>, out: &mut Vec<Id>, depth: u32) {
    if depth > 64 {
        return;
    }
    for (k, v) in d.entries().take(100_000) {
        if &*k == b"Parent" {
            continue;
        }
        collect_refs(&v, out, depth.saturating_add(1));
    }
}

fn collect_obj(o: &Object<'_>, out: &mut Vec<Id>, depth: u32) {
    match o {
        Object::Array(a) => {
            for x in a.raw_iter().take(1_000_000) {
                collect_refs(&x, out, depth.saturating_add(1));
            }
        }
        Object::Dict(d) => collect_dict(d, out, depth.saturating_add(1)),
        Object::Stream(s) => collect_dict(s.dict(), out, depth.saturating_add(1)),
        _ => {}
    }
}

fn ref_bytes(r: &hayro::hayro_interpret::hayro_syntax::object::ObjRef, map: &IdMap, out: &mut Vec<u8>) {
    match map.get(&(r.obj_number, r.gen_number)) {
        Some(n) => out.extend_from_slice(format!("{n} 0 R").as_bytes()),
        None => out.extend_from_slice(b"null"),
    }
}

fn value_bytes(v: &MaybeRef<Object<'_>>, map: &IdMap, out: &mut Vec<u8>, depth: u32) {
    match v {
        MaybeRef::Ref(r) => ref_bytes(r, map, out),
        MaybeRef::NotRef(o) => object_bytes(o, map, out, depth.saturating_add(1)),
    }
}

fn object_bytes(o: &Object<'_>, map: &IdMap, out: &mut Vec<u8>, depth: u32) {
    if depth > 64 {
        out.extend_from_slice(b"null");
        return;
    }
    match o {
        Object::Null(_) => out.extend_from_slice(b"null"),
        Object::Boolean(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        Object::Number(n) => out.extend_from_slice(cc_takeoff::jv::num_str(n.as_f64()).as_bytes()),
        Object::String(s) => hex_string(out, s.as_bytes()),
        Object::Name(n) => name_bytes(out, n),
        Object::Array(a) => {
            out.push(b'[');
            for (i, x) in a.raw_iter().take(1_000_000).enumerate() {
                if i > 0 {
                    out.push(b' ');
                }
                value_bytes(&x, map, out, depth.saturating_add(1));
            }
            out.push(b']');
        }
        Object::Dict(d) => dict_bytes(d, map, out, depth.saturating_add(1), None),
        // a direct stream is not allowed in a valid file
        Object::Stream(_) => out.extend_from_slice(b"null"),
    }
}

/// A dict of the source with its references remapped; /Parent is replaced by the new Pages node when given.
fn dict_bytes(d: &Dict<'_>, map: &IdMap, out: &mut Vec<u8>, depth: u32, parent: Option<u32>) {
    out.extend_from_slice(b"<<");
    for (k, v) in d.entries().take(100_000) {
        if &*k == b"Parent" {
            continue;
        }
        name_bytes(out, &k);
        out.push(b' ');
        value_bytes(&v, map, out, depth.saturating_add(1));
        out.push(b'\n');
    }
    if let Some(p) = parent {
        out.extend_from_slice(format!(" /Parent {p} 0 R").as_bytes());
    }
    out.extend_from_slice(b">>");
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn index_of(n: f64) -> Option<usize> {
    if n.is_finite() && n >= 0.0 && n.fract() == 0.0 && n <= 9_007_199_254_740_991.0 { Some(n as usize) } else { None }
}

fn page_ids(pdf: &Pdf, picks: &[usize]) -> Result<Vec<Id>, String> {
    let pages = pdf.pages();
    let mut out: Vec<Id> = Vec::new();
    for &i in picks {
        let Some(p) = pages.get(i) else { continue };
        let Some(id) = p.raw().obj_id().and_then(id_parts) else { return Err("a page is not an indirect object".to_string()) };
        out.push((i32::try_from(id.0).unwrap_or(0), i32::from(id.1)));
    }
    Ok(out)
}

/// One new PDF of the selected pages of each source (pdf-lib's `copyPages` + addPage).
pub fn merge_pages(sources: &[(Vec<u8>, Vec<usize>)]) -> Result<Vec<u8>, String> {
    let mut w = Writer::new(1);
    // the new Pages node, written after the copies: its number is known to the page dicts (their /Parent)
    let pages_id = w.alloc();
    let mut kids: Vec<PO> = Vec::new();
    for (bytes, picks) in sources {
        if picks.is_empty() {
            continue;
        }
        let tr = read_trailer(bytes)?;
        if tr.encrypted {
            return Err("The PDF is encrypted.".to_string());
        }
        let pdf = Pdf::new(bytes.clone()).map_err(|e| format!("{e:?}"))?;
        let wanted = page_ids(&pdf, picks)?;
        if wanted.is_empty() {
            continue;
        }
        // every object the picked pages reach
        let mut order: Vec<Id> = Vec::new();
        let mut seen: HashSet<Id> = HashSet::new();
        for id in &wanted {
            if seen.insert(*id) {
                order.push(*id);
            }
        }
        let mut i = 0usize;
        while let Some(&id) = order.get(i) {
            i = i.saturating_add(1);
            let xref = pdf.xref();
            let Some(obj) = xref.get::<Object<'_>>(ObjectIdentifier::new(id.0, id.1)) else { continue };
            let mut refs: Vec<Id> = Vec::new();
            collect_obj(&obj, &mut refs, 0);
            for r in refs {
                if seen.insert(r) {
                    order.push(r);
                }
            }
        }
        let mut map: IdMap = HashMap::new();
        for id in &order {
            let n = w.alloc();
            map.insert(*id, n);
        }
        let wanted_set: HashSet<Id> = wanted.iter().copied().collect();
        for id in &order {
            let xref = pdf.xref();
            let Some(obj) = xref.get::<Object<'_>>(ObjectIdentifier::new(id.0, id.1)) else { continue };
            let Some(&new) = map.get(id) else { continue };
            let body: Vec<u8> = match &obj {
                Object::Stream(s) => {
                    let raw = s.raw_data();
                    let mut dict: Vec<(String, PO)> = Vec::new();
                    for (k, v) in s.dict().entries().take(100_000) {
                        if &*k == b"Length" || &*k == b"Parent" {
                            continue;
                        }
                        let mut b = Vec::new();
                        value_bytes(&v, &map, &mut b, 0);
                        dict.push((String::from_utf8_lossy(&k).into_owned(), PO::Raw(b)));
                    }
                    let refs: Vec<(&str, PO)> = dict.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                    stream_obj(refs, raw.as_ref())
                }
                Object::Dict(d) => {
                    let mut b = Vec::new();
                    dict_bytes(d, &map, &mut b, 0, if wanted_set.contains(id) { Some(pages_id) } else { None });
                    b
                }
                other => {
                    let mut b = Vec::new();
                    object_bytes(other, &map, &mut b, 0);
                    b
                }
            };
            w.put(new, 0, body);
        }
        for id in &wanted {
            if let Some(&n) = map.get(id) {
                kids.push(PO::Ref(n, 0));
            }
        }
    }
    let count = kids.len();
    let mut body = Vec::new();
    write(&mut body, &PO::dict(vec![("Type", PO::name("Pages")), ("Kids", PO::Arr(kids)), ("Count", PO::Num(count as f64))]));
    w.put(pages_id, 0, body);
    let cat = w.add(&PO::dict(vec![("Type", PO::name("Catalog")), ("Pages", PO::Ref(pages_id, 0))]));
    Ok(w.finish(b"", vec![("Root", cat)]))
}

/// `packageSheetsPdf`: the sheets holding the package's marks, marks drawn in, as one PDF; None when no mark of the
/// package is on any sheet.
pub fn package_sheets_pdf(files: &[SheetsFile], state: &Value, item_ids: &[String], legend: bool) -> Result<Option<Sheets>, String> {
    let ids: HashSet<&str> = item_ids.iter().map(String::as_str).collect();
    let marks: Vec<Value> = state
        .get("marks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|m| cc_takeoff::jv::str(m.get("item")).is_some_and(|it| ids.contains(it)))
        .collect();
    if marks.is_empty() {
        return Ok(None);
    }
    let mut sources: Vec<(Vec<u8>, Vec<usize>)> = Vec::new();
    for f in files {
        let pre = format!("{}:", f.hash);
        let mine: Vec<Value> =
            marks.iter().filter(|m| cc_takeoff::jv::str(m.get("sheet")).is_some_and(|s| s.starts_with(&pre))).cloned().collect();
        if mine.is_empty() {
            continue;
        }
        let mut used: Vec<f64> = Vec::new();
        for m in &mine {
            let s = cc_takeoff::jv::str(m.get("sheet")).unwrap_or("");
            let rest = s.split_once(':').map_or("", |(_, r)| r);
            let n = cc_takeoff::jv::str_to_number(rest);
            if !used.iter().any(|x| *x == n) {
                used.push(n);
            }
        }
        used.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let picks: Vec<usize> =
            used.iter().filter_map(|n| if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 { index_of(*n) } else { None }).collect();
        let mut st = state.clone();
        if let Some(o) = st.as_object_mut() {
            o.insert("marks".into(), Value::Array(mine.clone()));
            o.insert("notes".into(), Value::Array(Vec::new()));
        }
        if f.kind == "cad" {
            // a drawing is drawn as a PDF first (cadpdf.js), as Export › Marked PDF does; its marks move onto those pages
            let Some(set) = f.cad.as_ref() else { continue };
            let made = crate::cadpdf::cad_sheets_pdf(set, &picks);
            let remapped = crate::cadpdf::remap_state(&st, &f.hash, &made.pages);
            let marked = pdf_with_marks(&made.bytes, &f.hash, &remapped, legend)?;
            let page_picks: Vec<usize> = (0..made.pages.len()).collect();
            sources.push((marked.bytes, page_picks));
        } else {
            let marked = pdf_with_marks(&f.bytes, &f.hash, &st, legend)?;
            sources.push((marked.bytes, picks));
        }
    }
    let total: usize = sources.iter().map(|(_, p)| p.len()).fold(0usize, |a, b| a.saturating_add(b));
    if total == 0 {
        return Ok(None);
    }
    let bytes = merge_pages(&sources)?;
    Ok(Some(Sheets { bytes, pages: total }))
}
