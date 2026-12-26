//! pages.js (insert, delete, rotate, reorder, extract pages), blank.js `blankPdf` / `drawGrid` and pdf-lib's
//! document creation, page tree editing and page copying as pages.js uses them. Each operation takes the file's bytes
//! and gives new bytes; the original is never touched.
//!
//! The page tree is edited the way pdf-lib edits it (`insertLeafNode` / `removeLeafNode` with their Count updates and
//! pruning, so a moved nested tree ends up flat, as pdf-lib leaves it); pages copied from another file go through a
//! copier that follows pdf-lib's `PDFObjectCopier` (inherited attributes moved onto the page, /Parent dropped, every
//! referenced object copied once).

use crate::libdoc::{LibDoc, Ref, deflate};
use crate::obj::{Dict, Obj, Stream};
use cc_markup::i18n::t0;
use cc_markup::pages::{
    BlankSpec, clean_blank, grid_content, order_delete, order_insert, order_move, order_replace, paper_metric, paper_size,
};
pub use cc_markup::pages::{Frame, same_frame};
use serde_json::Value;
use std::collections::HashSet;

/// `PDFDocument.load(bytes, {updateMetadata: false})` as pages.js calls it.
pub fn load(bytes: &[u8]) -> Result<LibDoc, String> {
    let doc = LibDoc::parse(bytes)?;
    if doc.is_encrypted() {
        return Err(t0("save.err.encrypted"));
    }
    Ok(doc)
}

/// pdf-lib's date string `D:YYYYMMDDHHmmSSZ`.
pub fn pdf_date(now: f64) -> Obj {
    let (y, mo, d, h, mi, s, _) = cc_markup::js::civil(now);
    let year = if y < 0 { format!("-{:03}", y.unsigned_abs()) } else { format!("{y:04}") };
    Obj::lit(&format!("D:{year}{mo:02}{d:02}{h:02}{mi:02}{s:02}Z"))
}

const PDF_LIB: &str = "pdf-lib (https://github.com/Hopding/pdf-lib)";

/// `PDFDocument.create()`: the page tree (1), the catalog (2) and the Info dictionary (3) pdf-lib starts with.
pub fn create(now: f64) -> LibDoc {
    let mut doc = LibDoc { header: (1, 7), ..LibDoc::default() };
    let pages = doc
        .register(Obj::Dict(Dict::new().with("Type", Obj::name("Pages")).with("Kids", Obj::Arr(Vec::new())).with("Count", Obj::Num(0.0))));
    let cat = doc.register(Obj::Dict(Dict::new().with("Type", Obj::name("Catalog")).with("Pages", Obj::Ref(pages.0, pages.1))));
    doc.root = Some(Obj::Ref(cat.0, cat.1));
    let info = doc.register(Obj::Dict(
        Dict::new()
            .with("Producer", Obj::hex_text(PDF_LIB))
            .with("Creator", Obj::hex_text(PDF_LIB))
            .with("CreationDate", pdf_date(now))
            .with("ModDate", pdf_date(now)),
    ));
    doc.info = Some(Obj::Ref(info.0, info.1));
    doc
}

/// The Info dictionary (made when missing, as `getInfoDict`).
pub fn info_mut(doc: &mut LibDoc) -> Option<&mut Dict> {
    let have = doc.info.as_ref().is_some_and(|i| doc.lookup(i).as_dict().is_some());
    if !have {
        let r = doc.register(Obj::Dict(Dict::new()));
        doc.info = Some(Obj::Ref(r.0, r.1));
    }
    match doc.info.clone() {
        Some(Obj::Ref(a, b)) => doc.get_mut((a, b)).and_then(Obj::as_dict_mut),
        _ => None,
    }
}

fn catalog_mut(doc: &mut LibDoc) -> Option<&mut Dict> {
    let r = doc.root_ref()?;
    doc.get_mut(r).and_then(Obj::as_dict_mut)
}

fn pages_root(doc: &LibDoc) -> Option<Ref> {
    let c = doc.root.as_ref().map(|r| doc.lookup(r))?.as_dict()?;
    c.get("Pages")?.as_ref()
}

fn dict_of(doc: &LibDoc, r: Ref) -> Option<&Dict> {
    doc.get(r).and_then(Obj::as_dict)
}

fn kind_of(doc: &LibDoc, r: Ref) -> Option<&'static str> {
    match dict_of(doc, r)?.get("Type").and_then(Obj::as_name) {
        Some("Pages") => Some("Pages"),
        Some("Page") => Some("Page"),
        _ => None,
    }
}

fn count_of(doc: &LibDoc, r: Ref) -> f64 {
    dict_of(doc, r).and_then(|d| d.get("Count")).map(|c| doc.lookup(c)).and_then(Obj::as_num).unwrap_or(f64::NAN)
}

/// The node's Kids (resolved).
fn kids_of(doc: &LibDoc, r: Ref) -> Vec<Obj> {
    dict_of(doc, r).and_then(|d| d.get("Kids")).map(|k| doc.lookup(k)).and_then(Obj::as_arr).map(<[Obj]>::to_vec).unwrap_or_default()
}

/// Change a node's Kids array in place (where it lives: in the node, or its own object).
fn edit_kids(doc: &mut LibDoc, r: Ref, f: impl FnOnce(&mut Vec<Obj>)) {
    let target = match dict_of(doc, r).and_then(|d| d.get("Kids")) {
        Some(Obj::Ref(a, b)) => Some((*a, *b)),
        _ => None,
    };
    match target {
        Some(k) => {
            if let Some(Obj::Arr(a)) = doc.get_mut(k) {
                f(a);
            }
        }
        None => {
            if let Some(d) = doc.get_mut(r).and_then(Obj::as_dict_mut) {
                let mut a = match d.get("Kids") {
                    Some(Obj::Arr(a)) => a.clone(),
                    _ => Vec::new(),
                };
                f(&mut a);
                d.set("Kids", Obj::Arr(a));
            }
        }
    }
}

/// `ascend`: the node and its parents, each Count moved by `delta`.
fn ascend_count(doc: &mut LibDoc, from: Ref, delta: f64) {
    let mut cur = Some(from);
    for _ in 0..64 {
        let Some(r) = cur else { break };
        let c = count_of(doc, r);
        let parent = dict_of(doc, r).and_then(|d| d.get("Parent")).and_then(Obj::as_ref);
        if let Some(d) = doc.get_mut(r).and_then(Obj::as_dict_mut) {
            d.set("Count", Obj::Num(c + delta));
        }
        cur = parent;
    }
}

fn insert_leaf(doc: &mut LibDoc, node: Ref, leaf: Ref, target: f64, depth: usize) -> Result<Option<Ref>, String> {
    if depth > 64 {
        return Err("Page tree too deep".into());
    }
    let kids = kids_of(doc, node);
    let count = count_of(doc, node);
    if target > count {
        return Err(format!("Invalid targetIndex specified: targetIndex={target} must be less than Count={count}"));
    }
    let mut remaining = target;
    for (idx, k) in kids.iter().enumerate() {
        if remaining == 0.0 {
            ascend_count(doc, node, 1.0);
            edit_kids(doc, node, |a| a.insert(idx.min(a.len()), Obj::Ref(leaf.0, leaf.1)));
            return Ok(None);
        }
        let Some(kr) = k.as_ref() else { continue };
        match kind_of(doc, kr) {
            Some("Pages") => {
                let kc = count_of(doc, kr);
                if kc > remaining {
                    return Ok(Some(insert_leaf(doc, kr, leaf, remaining, depth.saturating_add(1))?.unwrap_or(kr)));
                }
                remaining -= kc;
            }
            Some("Page") => remaining -= 1.0,
            _ => {}
        }
    }
    if remaining == 0.0 {
        ascend_count(doc, node, 1.0);
        edit_kids(doc, node, |a| a.push(Obj::Ref(leaf.0, leaf.1)));
        return Ok(None);
    }
    Err(format!("Failed to insertLeafNode at targetIndex={target} due to corrupt page tree"))
}

fn remove_leaf(doc: &mut LibDoc, node: Ref, target: f64, depth: usize) -> Result<(), String> {
    if depth > 64 {
        return Err("Page tree too deep".into());
    }
    let kids = kids_of(doc, node);
    let count = count_of(doc, node);
    if target >= count {
        return Err(format!("Invalid targetIndex specified: targetIndex={target} must be less than Count={count}"));
    }
    let mut remaining = target;
    for (idx, k) in kids.iter().enumerate() {
        let Some(kr) = k.as_ref() else { continue };
        match kind_of(doc, kr) {
            Some("Pages") => {
                let kc = count_of(doc, kr);
                if kc > remaining {
                    remove_leaf(doc, kr, remaining, depth.saturating_add(1))?;
                    if kids_of(doc, kr).is_empty() {
                        edit_kids(doc, node, |a| {
                            if idx < a.len() {
                                a.remove(idx);
                            }
                        });
                    }
                    return Ok(());
                }
                remaining -= kc;
            }
            Some("Page") => {
                if remaining == 0.0 {
                    ascend_count(doc, node, -1.0);
                    edit_kids(doc, node, |a| {
                        if idx < a.len() {
                            a.remove(idx);
                        }
                    });
                    return Ok(());
                }
                remaining -= 1.0;
            }
            _ => {}
        }
    }
    Err(format!("Failed to removeLeafNode at targetIndex={target} due to corrupt page tree"))
}

/// `doc.insertPage(index, page)` for a page object already in the document.
pub fn insert_page(doc: &mut LibDoc, index: usize, page: Ref) -> Result<(), String> {
    let root = pages_root(doc).ok_or("No page tree")?;
    let parent = insert_leaf(doc, root, page, index as f64, 0)?.unwrap_or(root);
    if let Some(d) = doc.get_mut(page).and_then(Obj::as_dict_mut) {
        d.set("Parent", Obj::Ref(parent.0, parent.1));
    }
    Ok(())
}

/// `doc.removePage(index)`.
pub fn remove_page(doc: &mut LibDoc, index: usize) -> Result<(), String> {
    let root = pages_root(doc).ok_or("No page tree")?;
    remove_leaf(doc, root, index as f64, 0)
}

/// `PDFPage.create(doc)` + `setSize(w, h)`: a new page object (not in the tree yet).
pub fn new_page(doc: &mut LibDoc, w: f64, h: f64) -> Ref {
    doc.register(Obj::Dict(
        Dict::new()
            .with("Type", Obj::name("Page"))
            .with("Parent", Obj::Ref(u32::MAX, 0))
            .with("Resources", Obj::Dict(Dict::new()))
            .with("MediaBox", Obj::nums(&[0.0, 0.0, w, h])),
    ))
}

/// `page.getWidth()` / `getHeight()` (the inherited media box, unnormalised) and `getRotation().angle`.
pub fn page_size(doc: &LibDoc, page: Ref) -> ([f64; 2], f64) {
    let Some(d) = dict_of(doc, page) else { return ([f64::NAN; 2], 0.0) };
    let mb: Vec<f64> = doc
        .inherited(d, "MediaBox")
        .and_then(Obj::as_arr)
        .map(|a| a.iter().map(|x| doc.lookup(x).as_num().unwrap_or(f64::NAN)).collect())
        .unwrap_or_default();
    let g = |i: usize| mb.get(i).copied().unwrap_or(f64::NAN);
    let rot = doc.inherited(d, "Rotate").and_then(Obj::as_num).unwrap_or(0.0);
    ([g(2) - g(0), g(3) - g(1)], rot)
}

/// `norm(deg)`: the nearest quarter turn in 0..360.
fn norm(deg: f64) -> f64 {
    ((cc_markup::js::round(deg / 90.0) * 90.0) % 360.0 + 360.0) % 360.0
}

fn set_rotation(doc: &mut LibDoc, page: Ref, deg: f64) {
    if let Some(d) = doc.get_mut(page).and_then(Obj::as_dict_mut) {
        d.set("Rotate", Obj::Num(deg));
    }
}

/// `relabel(lib, doc, labels, order)`.
fn relabel(doc: &mut LibDoc, labels: Option<&[String]>, order: &[Option<f64>]) {
    if let Some(c) = catalog_mut(doc) {
        c.delete("PageLabels");
    }
    let Some(labels) = labels.filter(|l| l.iter().any(|x| !x.is_empty())) else { return };
    let mut nums = Vec::new();
    for (i, old) in order.iter().enumerate() {
        let l = old.and_then(|o| labels.get(cc_markup::js::f2usize(o))).filter(|s| !s.is_empty()).cloned();
        let text = l.unwrap_or_else(|| (i.saturating_add(1)).to_string());
        nums.push(Obj::Num(i as f64));
        nums.push(Obj::Dict(Dict::new().with("P", Obj::hex_text(&text))));
    }
    if let Some(c) = catalog_mut(doc) {
        c.set("PageLabels", Obj::Dict(Dict::new().with("Nums", Obj::Arr(nums))));
    }
}

fn uniq_sorted(idx: &[f64], n: usize) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for &i in idx {
        if i.fract() == 0.0 && i >= 0.0 && i < n as f64 {
            let u = cc_markup::js::f2usize(i);
            if !out.contains(&u) {
                out.push(u);
            }
        }
    }
    out.sort_unstable();
    out
}

/// `rotatePages(lib, bytes, indices, delta)`.
pub fn rotate_pages(bytes: &[u8], indices: &[f64], delta: f64) -> Result<Vec<u8>, String> {
    let mut doc = load(bytes)?;
    let pages = doc.pages();
    let idx = uniq_sorted(indices, pages.len());
    if idx.is_empty() {
        return Err(t0("pages.err.none"));
    }
    for i in idx {
        let Some(&p) = pages.get(i) else { continue };
        let (_, rot) = page_size(&doc, p);
        set_rotation(&mut doc, p, norm(rot + delta));
    }
    Ok(doc.save())
}

/// `deletePages(lib, bytes, indices, {labels})`.
pub fn delete_pages(bytes: &[u8], indices: &[f64], labels: Option<&[String]>) -> Result<Vec<u8>, String> {
    let mut doc = load(bytes)?;
    let n = doc.pages().len();
    let idx = uniq_sorted(indices, n);
    if idx.is_empty() {
        return Err(t0("pages.err.none"));
    }
    if idx.len() >= n {
        return Err(t0("pages.err.all"));
    }
    for &i in idx.iter().rev() {
        remove_page(&mut doc, i)?;
    }
    let idxf: Vec<f64> = idx.iter().map(|i| *i as f64).collect();
    let order: Vec<Option<f64>> = order_delete(n as f64, &idxf).into_iter().map(Some).collect();
    relabel(&mut doc, labels, &order);
    Ok(doc.save())
}

/// `movePages(lib, bytes, indices, to, {labels})` (the same bytes back when nothing moves).
pub fn move_pages(bytes: &[u8], indices: &[f64], to: f64, labels: Option<&[String]>) -> Result<Vec<u8>, String> {
    let mut doc = load(bytes)?;
    let pages = doc.pages();
    let n = pages.len();
    let order = order_move(n as f64, indices, to);
    if order.iter().enumerate().all(|(i, v)| *v == i as f64) {
        return Ok(bytes.to_vec());
    }
    for i in (0..n).rev() {
        remove_page(&mut doc, i)?;
    }
    for (k, i) in order.iter().enumerate() {
        if let Some(&p) = pages.get(cc_markup::js::f2usize(*i)) {
            insert_page(&mut doc, k, p)?;
        }
    }
    let ord: Vec<Option<f64>> = order.into_iter().map(Some).collect();
    relabel(&mut doc, labels, &ord);
    Ok(doc.save())
}

/// pdf-lib's `PDFObjectCopier` from one document into another. pdf-lib remembers every dictionary, array and stream
/// it has copied by object identity (a direct object is identified here by the indirect object holding it and its
/// path inside it), and an object reached again while it is still being copied — a page reached through an
/// annotation's /P while its /Annots array is being copied — is the copy in progress: no new references are taken for
/// its contents, which keeps every object number as pdf-lib's. Such a re-reached copy only ever lands in the orphan
/// page copy pdf-lib makes for /P (outside the page tree); it is written empty here, where pdf-lib writes the shared
/// array (an invisible difference).
struct Copier<'a> {
    src: &'a LibDoc,
    map: std::collections::HashMap<Ref, Ref>,
    done: std::collections::HashMap<(Ref, String), Option<Obj>>,
}

type Id = Option<(Ref, String)>;

fn child(id: &Id, k: &str) -> Id {
    id.as_ref().map(|(r, p)| (*r, format!("{p}/{k}")))
}

impl Copier<'_> {
    fn copy(&mut self, dest: &mut LibDoc, o: &Obj, id: Id, depth: usize) -> Obj {
        if depth > 200 {
            return Obj::Null;
        }
        if let Obj::Ref(a, b) = o {
            let r = (*a, *b);
            if let Some(n) = self.map.get(&r) {
                return Obj::Ref(n.0, n.1);
            }
            let n = dest.next_ref();
            self.map.insert(r, n);
            if let Some(v) = self.src.get(r) {
                let v = v.clone();
                let c = self.copy(dest, &v, Some((r, String::new())), depth.saturating_add(1));
                dest.put(n, c);
            }
            return Obj::Ref(n.0, n.1);
        }
        let is_page = matches!(o, Obj::Dict(d) if d.get("Type").and_then(Obj::as_name) == Some("Page"));
        let container = matches!(o, Obj::Dict(_) | Obj::Arr(_) | Obj::Stream(_));
        if container
            && !is_page
            && let Some(key) = id.clone()
        {
            match self.done.get(&key) {
                Some(Some(v)) => return v.clone(),
                Some(None) => {
                    return match o {
                        Obj::Arr(_) => Obj::Arr(Vec::new()),
                        _ => Obj::Dict(Dict::new()),
                    };
                }
                None => {
                    self.done.insert(key, None);
                }
            }
        }
        let out = match o {
            Obj::Dict(d) => {
                let mut out = Dict::new();
                if is_page {
                    for (k, v, vid) in self.page_entries(d, &id) {
                        let c = self.copy(dest, &v, vid, depth.saturating_add(1));
                        out.set(&k, c);
                    }
                } else {
                    for (k, v) in &d.0 {
                        let c = self.copy(dest, v, child(&id, k), depth.saturating_add(1));
                        out.set(k, c);
                    }
                }
                Obj::Dict(out)
            }
            Obj::Arr(a) => Obj::Arr(
                a.iter().enumerate().map(|(i, x)| self.copy(dest, x, child(&id, &i.to_string()), depth.saturating_add(1))).collect(),
            ),
            Obj::Stream(s) => {
                let mut nd = Dict::new();
                for (k, v) in &s.dict.0 {
                    let c = self.copy(dest, v, child(&id, k), depth.saturating_add(1));
                    nd.set(k, c);
                }
                Obj::Stream(Box::new(Stream { dict: nd, data: s.data.clone() }))
            }
            x => x.clone(),
        };
        if container
            && !is_page
            && let Some(key) = id
        {
            self.done.insert(key, Some(out.clone()));
        }
        out
    }
    /// `copyPDFPage`: the page's entries with the inherited ones moved onto it and /Parent dropped, each with the
    /// identity of the object it came from.
    fn page_entries(&self, d: &Dict, id: &Id) -> Vec<(String, Obj, Id)> {
        let mut out: Vec<(String, Obj, Id)> = d.0.iter().map(|(k, v)| (k.clone(), v.clone(), child(id, k))).collect();
        for k in ["Resources", "MediaBox", "CropBox", "Rotate"] {
            if d.get(k).is_some() {
                continue;
            }
            let mut parent = d.get("Parent").and_then(Obj::as_ref);
            for _ in 0..64 {
                let Some(pr) = parent else { break };
                let Some(pd) = self.src.get(pr).and_then(Obj::as_dict) else { break };
                if let Some(v) = pd.get(k) {
                    if !matches!(v, Obj::Null) {
                        out.push((k.to_string(), v.clone(), Some((pr, format!("/{k}")))));
                    }
                    break;
                }
                parent = pd.get("Parent").and_then(Obj::as_ref);
            }
        }
        out.retain(|(k, _, _)| k != "Parent");
        out
    }
}

/// `doc.copyPages(src, indices)` → the new page objects (registered, not in the tree).
fn copy_pages(dest: &mut LibDoc, src: &LibDoc, indices: &[usize]) -> Vec<Ref> {
    let src_pages = src.pages();
    let mut cp = Copier { src, map: std::collections::HashMap::new(), done: std::collections::HashMap::new() };
    let mut out = Vec::new();
    for i in indices {
        let Some(&p) = src_pages.get(*i) else { continue };
        let Some(node) = src.get(p).cloned() else { continue };
        let c = cp.copy(dest, &node, Some((p, String::new())), 0);
        out.push(dest.register(c));
    }
    out
}

/// `insertPages(lib, bytes, srcBytes, at, {indices, labels})` → (bytes, count).
pub fn insert_pages(
    bytes: &[u8],
    src_bytes: &[u8],
    at: f64,
    indices: Option<&[f64]>,
    labels: Option<&[String]>,
) -> Result<(Vec<u8>, usize), String> {
    let mut doc = load(bytes)?;
    let src = load(src_bytes)?;
    let sn = src.pages().len();
    let idx: Vec<usize> = match indices {
        Some(ix) => uniq_sorted(ix, sn),
        None => (0..sn).collect(),
    };
    if idx.is_empty() {
        return Err(t0("pages.err.none"));
    }
    let copies = copy_pages(&mut doc, &src, &idx);
    let n = doc.pages().len();
    let a = cc_markup::js::max(0.0, cc_markup::js::min(n as f64, at));
    let a = if a.is_nan() { 0 } else { cc_markup::js::f2usize(a) };
    for (k, p) in copies.iter().enumerate() {
        insert_page(&mut doc, a.saturating_add(k), *p)?;
    }
    let order = order_insert(n as f64, a as f64, copies.len() as f64);
    relabel(&mut doc, labels, &order);
    Ok((doc.save(), copies.len()))
}

/// `drawGrid(lib, doc, page, grid, metric)`: the grid as a compressed content stream of its own, added to the
/// page (pdf-lib's `addContentStream`, which normalises the page first).
pub fn draw_grid(doc: &mut LibDoc, page: Ref, grid: &str, metric: bool) -> bool {
    let ([w, h], _) = page_size(doc, page);
    let text = grid_content(w, h, grid, metric);
    if text.is_empty() {
        return false;
    }
    let r = doc.register(Obj::Stream(Box::new(Stream {
        dict: Dict::new().with("Filter", Obj::name("FlateDecode")),
        data: deflate(text.as_bytes()),
    })));
    add_content_stream(doc, page, r);
    true
}

/// `PDFPageLeaf.addContentStream` (with `normalize`, no q/Q wrapping: pages made here and pages read do not wrap
/// for this call in pdf-lib either when it is the first normalisation of a created page; read pages get the wrap).
fn add_content_stream(doc: &mut LibDoc, page: Ref, r: Ref) {
    let Some(mut pd) = dict_of(doc, page).cloned() else { return };
    let mut contents: Vec<Obj> = match pd.get("Contents").cloned() {
        Some(Obj::Ref(a, b)) => match doc.get((a, b)) {
            Some(Obj::Stream(_)) => vec![Obj::Ref(a, b)],
            Some(Obj::Arr(x)) => x.clone(),
            _ => Vec::new(),
        },
        Some(Obj::Arr(x)) => x,
        _ => Vec::new(),
    };
    let res = doc.inherited(&pd, "Resources").and_then(|r| if let Obj::Dict(d) = r { Some(d.clone()) } else { None }).unwrap_or_default();
    let mut res = res;
    for k in ["Font", "XObject", "ExtGState"] {
        let v =
            res.get(k).map(|x| doc.lookup(x).clone()).and_then(|x| if let Obj::Dict(d) = x { Some(d) } else { None }).unwrap_or_default();
        res.set(k, Obj::Dict(v));
    }
    pd.set("Resources", Obj::Dict(res));
    if !pd.has("Annots") {
        pd.set("Annots", Obj::Arr(Vec::new()));
    }
    contents.push(Obj::Ref(r.0, r.1));
    pd.set("Contents", Obj::Arr(contents));
    doc.put(page, Obj::Dict(pd));
}

/// `insertBlank(lib, bytes, at, {size, labels, grid})`.
pub fn insert_blank(
    bytes: &[u8],
    at: f64,
    size: Option<[f64; 2]>,
    labels: Option<&[String]>,
    grid: Option<(&str, bool)>,
) -> Result<Vec<u8>, String> {
    let mut doc = load(bytes)?;
    let pages = doc.pages();
    let n = pages.len();
    let a = cc_markup::js::max(0.0, cc_markup::js::min(n as f64, at));
    let a = if a.is_nan() { 0 } else { cc_markup::js::f2usize(a) };
    let rf = if n > 0 { pages.get(a.saturating_sub(1)).copied() } else { None };
    let ([rw, rh], rrot) = rf.map_or(([612.0, 792.0], 0.0), |p| page_size(&doc, p));
    let wh = size.unwrap_or([rw, rh]);
    let pg = new_page(&mut doc, wh[0], wh[1]);
    insert_page(&mut doc, a, pg)?;
    if rf.is_some() && size.is_none() {
        set_rotation(&mut doc, pg, norm(rrot));
    }
    if let Some((g, metric)) = grid {
        draw_grid(&mut doc, pg, g, metric);
    }
    relabel(&mut doc, labels, &order_insert(n as f64, a as f64, 1.0));
    Ok(doc.save())
}

/// `extractPages(lib, bytes, indices)` at time `now`.
pub fn extract_pages(bytes: &[u8], indices: &[f64], now: f64) -> Result<Vec<u8>, String> {
    let src = load(bytes)?;
    let sn = src.pages().len();
    let mut idx: Vec<usize> = Vec::new();
    for &i in indices {
        if i.fract() == 0.0 && i >= 0.0 && i < sn as f64 {
            let u = cc_markup::js::f2usize(i);
            if !idx.contains(&u) {
                idx.push(u);
            }
        }
    }
    if idx.is_empty() {
        return Err(t0("pages.err.none"));
    }
    let mut doc = create(now);
    let copies = copy_pages(&mut doc, &src, &idx);
    for (k, p) in copies.iter().enumerate() {
        insert_page(&mut doc, k, *p)?;
    }
    let title = src
        .info
        .as_ref()
        .map(|i| src.lookup(i))
        .and_then(Obj::as_dict)
        .and_then(|d| d.get("Title"))
        .map(|t| src.lookup(t))
        .and_then(Obj::decode_text);
    if let Some(info) = info_mut(&mut doc) {
        if let Some(t) = title.filter(|t| !t.is_empty()) {
            info.set("Title", Obj::hex_text(&t));
        }
        info.set("Producer", Obj::hex_text("MarkupCraft"));
    }
    Ok(doc.save())
}

/// `content-clip.js` `copyContent`'s new document: page `index` of `src` copied alone into a fresh document (fonts and
/// pictures it uses come with it), its annotations and structure entries dropped, `/MediaBox` set to `box`
/// (`[x0, y0, x1, y1]`) and `/Rotate` to 0 — the saved bytes of that one-page PDF.
pub fn single_page_pdf(src: &LibDoc, index: usize, box_: [f64; 4], now: f64) -> Result<Vec<u8>, String> {
    let mut doc = create(now);
    let copies = copy_pages(&mut doc, src, &[index]);
    let Some(&p) = copies.first() else {
        return Err("no page".to_string());
    };
    if let Some(d) = doc.get_mut(p).and_then(Obj::as_dict_mut) {
        for k in ["Annots", "B", "StructParents", "Tabs", "AA", "CropBox", "BleedBox", "TrimBox", "ArtBox"] {
            d.delete(k);
        }
        d.set("MediaBox", Obj::Arr(vec![Obj::Num(box_[0]), Obj::Num(box_[1]), Obj::Num(box_[2] - box_[0]), Obj::Num(box_[3] - box_[1])]));
        d.set("Rotate", Obj::Num(0.0));
    }
    insert_page(&mut doc, 0, p)?;
    Ok(doc.save())
}

/// printSheets' PDF (`PDFDocument.create()`, `copyPages` of each part in order, `setTitle`, saved without object
/// streams) at time `now` → (bytes, pages copied).
pub fn print_pdf(parts: &[(&[u8], Vec<usize>)], title: &str, now: f64) -> Result<(Vec<u8>, usize), String> {
    let mut doc = create(now);
    let mut n = 0usize;
    for (bytes, idx) in parts {
        let src = load(bytes)?;
        for p in copy_pages(&mut doc, &src, idx) {
            insert_page(&mut doc, n, p)?;
            n = n.saturating_add(1);
        }
    }
    if let Some(info) = info_mut(&mut doc) {
        info.set("Title", Obj::hex_text(title));
    }
    Ok((doc.save(), n))
}

/// `blankPdf(lib, raw, {title})` at time `now`.
pub fn blank_pdf(raw: Option<&Value>, title: &str, now: f64) -> Vec<u8> {
    let spec: BlankSpec = clean_blank(raw);
    let mut doc = create(now);
    let [w, h] = paper_size(&spec);
    let metric = paper_metric(spec.paper);
    let mut i = 0.0;
    while i < spec.pages {
        let n = doc.pages().len();
        let pg = new_page(&mut doc, w, h);
        if insert_page(&mut doc, n, pg).is_ok() {
            draw_grid(&mut doc, pg, spec.grid, metric);
        }
        i += 1.0;
    }
    let note = format!("{{\"paper\":{},\"orient\":{},\"grid\":{}}}", json_str(spec.paper), json_str(spec.orient), json_str(spec.grid));
    if let Some(info) = info_mut(&mut doc) {
        if !title.is_empty() {
            info.set("Title", Obj::hex_text(title));
        }
        info.set("Producer", Obj::hex_text("MarkupCraft"));
        info.set("Creator", Obj::hex_text("MarkupCraft"));
        info.set(crate::BLANK_KEY, Obj::hex_text(&note));
    }
    doc.save()
}

fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/* ---- Replace pages (FX.848) ---- */

/// An attribute as pdf-lib's `PDFDict.get` reads it: an explicit `null` is "no value".
fn defined<'a>(d: &'a Dict, k: &str) -> Option<&'a Obj> {
    d.get(k).filter(|v| !matches!(v, Obj::Null))
}

fn page_dict(doc: &LibDoc, page: Ref) -> Option<&Dict> {
    match doc.get(page) {
        Some(Obj::Dict(d)) => Some(d),
        _ => None,
    }
}

/// `getInheritableAttribute`: the page's own value, else its /Parent chain's (an explicit null is absent).
fn inheritable<'a>(doc: &'a LibDoc, start: &'a Dict, key: &str) -> Option<&'a Obj> {
    let mut d = start;
    for _ in 0..64 {
        if let Some(v) = defined(d, key) {
            return Some(v);
        }
        let p = match d.get("Parent") {
            Some(p) if !matches!(p, Obj::Null) => p,
            _ => return None,
        };
        d = match doc.lookup(p) {
            Obj::Dict(nd) => nd,
            _ => return None,
        };
    }
    None
}

/// `context.lookupMaybe(v, PDFArray)` as a slice: a ref resolved once, and only an array.
fn resolved_arr<'a>(doc: &'a LibDoc, raw: &'a Obj) -> Option<&'a [Obj]> {
    match raw {
        Obj::Ref(a, b) => doc.get((*a, *b)).and_then(Obj::as_arr),
        Obj::Arr(a) => Some(a),
        _ => None,
    }
}

/// `frameOf(lib, page)`: the visible box (the inheritable /CropBox, else the inheritable /MediaBox), the inheritable
/// turn, and the page's own /UserUnit.
pub fn frame_of(doc: &LibDoc, page: Ref) -> Result<Frame, String> {
    let d = page_dict(doc, page).ok_or_else(|| "Page dictionary missing.".to_string())?;
    let arr = match inheritable(doc, d, "CropBox").and_then(|v| resolved_arr(doc, v)) {
        Some(a) => a,
        None => {
            let media = inheritable(doc, d, "MediaBox").ok_or_else(|| "Page has no MediaBox.".to_string())?;
            resolved_arr(doc, media).ok_or_else(|| "Page has no MediaBox.".to_string())?
        }
    };
    if arr.len() != 4 {
        return Err(format!("Attempted to convert PDFArray with {} elements to rectangle, but must have exactly 4 elements.", arr.len()));
    }
    let mut n = [0.0f64; 4];
    for (i, slot) in n.iter_mut().enumerate() {
        let raw = arr.get(i).unwrap_or(&Obj::Null);
        let v = match raw {
            Obj::Ref(a, b) => doc.get((*a, *b)).unwrap_or(&Obj::Null),
            x => x,
        };
        *slot = v.as_num().ok_or_else(|| "Page box entry is not a number.".to_string())?;
    }
    let rot = match inheritable(doc, d, "Rotate") {
        Some(raw) => {
            let v = match raw {
                Obj::Ref(a, b) => doc.get((*a, *b)).unwrap_or(&Obj::Null),
                x => x,
            };
            norm(v.as_num().unwrap_or(0.0))
        }
        None => 0.0,
    };
    let uu = match defined(d, "UserUnit") {
        Some(Obj::Ref(a, b)) => doc.get((*a, *b)).and_then(Obj::as_num).unwrap_or(1.0),
        Some(v) => v.as_num().unwrap_or(1.0),
        None => 1.0,
    };
    Ok(Frame { x: n[0], y: n[1], w: n[2] - n[0], h: n[3] - n[1], rot, uu })
}

/// `pageFrames(lib, bytes)`: each page's frame, in page order.
pub fn page_frames(bytes: &[u8]) -> Result<Vec<Frame>, String> {
    let doc = load(bytes)?;
    let pages = doc.pages();
    let mut out = Vec::with_capacity(pages.len());
    for p in pages {
        out.push(frame_of(&doc, p)?);
    }
    Ok(out)
}

/// Annotation kinds that are markups (they go with a page's markups); links, form fields and media belong to the
/// old page's own content.
const MARKUP_SUBTYPES: [&str; 15] = [
    "Text",
    "FreeText",
    "Line",
    "Square",
    "Circle",
    "Polygon",
    "PolyLine",
    "Highlight",
    "Underline",
    "Squiggly",
    "StrikeOut",
    "Stamp",
    "Caret",
    "Ink",
    "FileAttachment",
];

#[derive(Debug, Clone)]
enum Step {
    Key(String),
    Idx(usize),
}

/// Where an object lives: an indirect object and the path of direct containers inside it.
#[derive(Debug, Clone)]
struct Loc {
    root: Ref,
    path: Vec<Step>,
}

#[derive(Debug, Clone)]
enum Task {
    Ref(Ref),
    Loc(Loc),
    Owned(Obj),
}

fn at<'a>(doc: &'a LibDoc, loc: &Loc) -> Option<&'a Obj> {
    let mut cur: &Obj = doc.get(loc.root)?;
    for step in &loc.path {
        cur = match step {
            Step::Key(k) => match cur {
                Obj::Dict(d) => d.get(k)?,
                Obj::Stream(s) => s.dict.get(k)?,
                _ => return None,
            },
            Step::Idx(i) => match cur {
                Obj::Arr(a) => a.get(*i)?,
                _ => return None,
            },
        };
    }
    Some(cur)
}

fn set_first(doc: &mut LibDoc, loc: &Loc, new: Obj) -> bool {
    let Some(root) = doc.get_mut(loc.root) else { return false };
    let mut cur: &mut Obj = root;
    for step in &loc.path {
        cur = match step {
            Step::Key(k) => match cur {
                Obj::Dict(d) => match d.0.iter_mut().find(|(x, _)| x == k) {
                    Some((_, v)) => v,
                    None => return false,
                },
                _ => return false,
            },
            Step::Idx(i) => match cur {
                Obj::Arr(a) => match a.get_mut(*i) {
                    Some(v) => v,
                    None => return false,
                },
                _ => return false,
            },
        };
    }
    if let Obj::Arr(a) = cur
        && let Some(slot) = a.first_mut()
    {
        *slot = new;
        return true;
    }
    false
}

/// `retarget(lib, doc, oldRef, newRef)`: every place that jumps to a page (outline, named destinations, link
/// actions, open action, additional actions) pointed at `old` now points at `new`. Iterative (a long outline is a
/// long chain) and never climbs into a page (an annotation's /P, a structure /Pg). Returns how many arrays were
/// rewritten.
pub fn retarget(doc: &mut LibDoc, old: Ref, new_ref: Ref) -> usize {
    let mut seen: HashSet<u32> = HashSet::new();
    let mut stack: Vec<Task> = Vec::new();
    if let Some(root) = doc.root_ref()
        && let Some(Obj::Dict(cat)) = doc.get(root)
    {
        for k in ["Outlines", "Names", "Dests", "OpenAction", "AA"] {
            let Some(v) = defined(cat, k).cloned() else { continue };
            match v {
                Obj::Ref(a, b) => stack.push(Task::Ref((a, b))),
                Obj::Dict(_) | Obj::Arr(_) => stack.push(Task::Loc(Loc { root, path: vec![Step::Key(k.to_string())] })),
                _ => {}
            }
        }
    }
    for p in doc.pages() {
        let Some(d) = page_dict(doc, p) else { continue };
        for k in ["Annots", "AA"] {
            let Some(v) = defined(d, k).cloned() else { continue };
            match v {
                Obj::Ref(a, b) => stack.push(Task::Ref((a, b))),
                Obj::Dict(_) | Obj::Arr(_) => stack.push(Task::Loc(Loc { root: p, path: vec![Step::Key(k.to_string())] })),
                _ => {}
            }
        }
    }
    let mut n = 0usize;
    while let Some(task) = stack.pop() {
        match task {
            Task::Ref(r) => {
                if !seen.insert(r.0) {
                    continue;
                }
                let Some(o) = doc.get(r) else { continue };
                let is_page = matches!(o, Obj::Dict(d) if d.get("Type").and_then(Obj::as_name) == Some("Page"));
                if is_page {
                    continue;
                }
                if matches!(o, Obj::Dict(_) | Obj::Arr(_)) {
                    stack.push(Task::Loc(Loc { root: r, path: Vec::new() }));
                }
            }
            Task::Loc(loc) => {
                if let Some((a, b)) = match at(doc, &loc) {
                    Some(Obj::Ref(a, b)) => Some((*a, *b)),
                    _ => None,
                } {
                    stack.push(Task::Ref((a, b)));
                    continue;
                }
                let replace = matches!(
                    at(doc, &loc),
                    Some(Obj::Arr(a))
                        if a.len() >= 2 && matches!(a.first(), Some(Obj::Ref(x, y)) if *x == old.0 && *y == old.1)
                );
                if replace {
                    if set_first(doc, &loc, Obj::Ref(new_ref.0, new_ref.1)) {
                        n = n.saturating_add(1);
                    }
                    continue;
                }
                let mut kids: Vec<Task> = Vec::new();
                match at(doc, &loc) {
                    Some(Obj::Arr(a)) => {
                        for (i, v) in a.iter().enumerate() {
                            match v {
                                Obj::Ref(x, y) => kids.push(Task::Ref((*x, *y))),
                                Obj::Dict(_) | Obj::Arr(_) => {
                                    let mut path = loc.path.clone();
                                    path.push(Step::Idx(i));
                                    kids.push(Task::Loc(Loc { root: loc.root, path }));
                                }
                                _ => {}
                            }
                        }
                    }
                    Some(Obj::Dict(d)) => {
                        for (k, v) in &d.0 {
                            if k == "Parent" || k == "P" {
                                continue;
                            }
                            match v {
                                Obj::Ref(x, y) => kids.push(Task::Ref((*x, *y))),
                                Obj::Dict(_) | Obj::Arr(_) => {
                                    let mut path = loc.path.clone();
                                    path.push(Step::Key(k.clone()));
                                    kids.push(Task::Loc(Loc { root: loc.root, path }));
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
                stack.extend(kids);
            }
            Task::Owned(_) => {}
        }
    }
    n
}

fn push_ref(doc: &LibDoc, r: Ref, seen: &mut HashSet<u32>, stack: &mut Vec<Task>) {
    if seen.insert(r.0)
        && let Some(o) = doc.get(r)
        && matches!(o, Obj::Dict(_) | Obj::Arr(_) | Obj::Stream(_))
    {
        stack.push(Task::Loc(Loc { root: r, path: Vec::new() }));
    }
}

fn push_raw(doc: &LibDoc, v: &Obj, seen: &mut HashSet<u32>, stack: &mut Vec<Task>) {
    match v {
        Obj::Ref(a, b) => push_ref(doc, (*a, *b), seen, stack),
        Obj::Dict(_) | Obj::Arr(_) => stack.push(Task::Owned(v.clone())),
        Obj::Stream(s) => stack.push(Task::Owned(Obj::Dict(s.dict.clone()))),
        _ => {}
    }
}

fn push_owned_children(doc: &LibDoc, o: &Obj, seen: &mut HashSet<u32>, stack: &mut Vec<Task>) {
    let push = |v: &Obj, seen: &mut HashSet<u32>, stack: &mut Vec<Task>| match v {
        Obj::Ref(x, y) => push_ref(doc, (*x, *y), seen, stack),
        Obj::Dict(_) | Obj::Arr(_) => stack.push(Task::Owned(v.clone())),
        Obj::Stream(s) => stack.push(Task::Owned(Obj::Dict(s.dict.clone()))),
        _ => {}
    };
    match o {
        Obj::Arr(a) => {
            for v in a {
                push(v, seen, stack);
            }
        }
        Obj::Dict(d) => {
            for (_, v) in &d.0 {
                push(v, seen, stack);
            }
        }
        Obj::Stream(s) => {
            for (_, v) in &s.dict.0 {
                push(v, seen, stack);
            }
        }
        _ => {}
    }
}

/// `dropUnreachable(lib, doc)`: objects nothing reaches any more (the replaced pages' content) are let go, so a
/// revised sheet does not make the file grow. Returns how many were dropped.
pub fn drop_unreachable(doc: &mut LibDoc) -> usize {
    let mut seen: HashSet<u32> = HashSet::new();
    let mut stack: Vec<Task> = Vec::new();
    let trailers: [Option<Obj>; 4] = [doc.root.clone(), doc.encrypt.clone(), doc.info.clone(), doc.id.clone()];
    for v in trailers.into_iter().flatten() {
        push_raw(doc, &v, &mut seen, &mut stack);
    }
    while let Some(task) = stack.pop() {
        match task {
            Task::Ref(r) => push_ref(doc, r, &mut seen, &mut stack),
            Task::Loc(loc) => {
                let mut kids: Vec<Task> = Vec::new();
                match at(doc, &loc) {
                    Some(Obj::Arr(a)) => {
                        for (i, v) in a.iter().enumerate() {
                            match v {
                                Obj::Ref(x, y) => push_ref(doc, (*x, *y), &mut seen, &mut kids),
                                Obj::Dict(_) | Obj::Arr(_) | Obj::Stream(_) => {
                                    let mut path = loc.path.clone();
                                    path.push(Step::Idx(i));
                                    kids.push(Task::Loc(Loc { root: loc.root, path }));
                                }
                                _ => {}
                            }
                        }
                    }
                    Some(Obj::Dict(d)) => {
                        for (k, v) in &d.0 {
                            match v {
                                Obj::Ref(x, y) => push_ref(doc, (*x, *y), &mut seen, &mut kids),
                                Obj::Dict(_) | Obj::Arr(_) | Obj::Stream(_) => {
                                    let mut path = loc.path.clone();
                                    path.push(Step::Key(k.clone()));
                                    kids.push(Task::Loc(Loc { root: loc.root, path }));
                                }
                                _ => {}
                            }
                        }
                    }
                    Some(Obj::Stream(s)) => {
                        for (k, v) in &s.dict.0 {
                            match v {
                                Obj::Ref(x, y) => push_ref(doc, (*x, *y), &mut seen, &mut kids),
                                Obj::Dict(_) | Obj::Arr(_) | Obj::Stream(_) => {
                                    let mut path = loc.path.clone();
                                    path.push(Step::Key(k.clone()));
                                    kids.push(Task::Loc(Loc { root: loc.root, path }));
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
                stack.extend(kids);
            }
            Task::Owned(o) => push_owned_children(doc, &o, &mut seen, &mut stack),
        }
    }
    let gone: Vec<Ref> = doc.objects.keys().filter(|r| !seen.contains(&r.0)).copied().collect();
    for r in &gone {
        doc.objects.remove(r);
    }
    gone.len()
}

fn annot_dict<'a>(doc: &'a LibDoc, it: &'a Obj) -> Option<&'a Dict> {
    match it {
        Obj::Ref(a, b) => match doc.get((*a, *b)) {
            Some(Obj::Dict(d)) => Some(d),
            _ => None,
        },
        Obj::Dict(d) => Some(d),
        _ => None,
    }
}

fn page_get(doc: &LibDoc, page: Ref, k: &str) -> Option<Obj> {
    page_dict(doc, page).and_then(|d| defined(d, k)).cloned()
}

fn page_set(doc: &mut LibDoc, page: Ref, k: &str, v: Obj) {
    if let Some(Obj::Dict(d)) = doc.get_mut(page) {
        d.set(k, v);
    }
}

/// What `replacePages` returns: the new bytes, pages put in, markups carried over, whether every replaced page was
/// the same frame, and objects let go.
#[derive(Debug, Clone)]
pub struct ReplaceResult {
    pub bytes: Vec<u8>,
    pub count: usize,
    pub kept: usize,
    pub same_frame: bool,
    pub freed: usize,
}

/// `replacePages(lib, bytes, srcBytes, at, {indices, labels, keepMarkups, count})`: the run of `count` pages from
/// `at` taken out and the chosen pages of another PDF put in their place. As many in as out: page for page (each
/// new page takes its old page's label, sheet name and, same frame, scale); else the first old page's things go to
/// the first new page. `keep_markups` carries the markup annotations (with their pop-ups) over; destinations that
/// pointed at a replaced page point at its replacement; unreachable old objects are let go.
pub fn replace_pages(
    bytes: &[u8],
    src_bytes: &[u8],
    at: f64,
    indices: Option<&[f64]>,
    labels: Option<&[String]>,
    keep_markups: bool,
    count: f64,
) -> Result<ReplaceResult, String> {
    let mut doc = load(bytes)?;
    let src = load(src_bytes)?;
    let n = doc.pages().len();
    if at.fract() != 0.0 || at < 0.0 || at >= n as f64 {
        return Err(t0("pages.err.none"));
    }
    let at_u = cc_markup::js::f2usize(at);
    let fcount = count.floor();
    let fcount = if fcount == 0.0 || fcount.is_nan() { 1.0 } else { fcount };
    let run_f = cc_markup::js::max(1.0, cc_markup::js::min((n - at_u) as f64, fcount));
    let run = if run_f.is_finite() { cc_markup::js::f2usize(run_f).max(1) } else { 1 };
    let sn = src.pages().len();
    let idx: Vec<usize> = match indices {
        Some(ix) => uniq_sorted(ix, sn),
        None => (0..sn).collect(),
    };
    if idx.is_empty() {
        return Err(t0("pages.err.none"));
    }
    let copies = copy_pages(&mut doc, &src, &idx);
    let olds: Vec<Ref> = doc.pages().into_iter().skip(at_u).take(run).collect();
    // which old page each new page stands for: one for one when the counts are the same, else the first for first
    let pairs: Vec<(usize, usize)> = if copies.len() == run { (0..run).map(|k| (k, k)).collect() } else { vec![(0, 0)] };
    let mut matches: Vec<bool> = Vec::with_capacity(pairs.len());
    for &(o, w) in &pairs {
        let fo = frame_of(&doc, olds[o])?;
        let fc = frame_of(&doc, copies[w])?;
        matches.push(same_frame(Some(&fo), Some(&fc), 0.5));
    }
    // the new pages in, before the old ones (so the pages around stay where they are), then the old ones out
    for (k, p) in copies.iter().enumerate() {
        insert_page(&mut doc, at_u.saturating_add(k), *p)?;
    }
    let mut kept = 0usize;
    for (pi, &(o, w)) in pairs.iter().enumerate() {
        let first = olds[o];
        let head = copies[w];
        // what stays with the sheet: the typed sheet name, the scale (same size only), and the markups when asked
        if let Some(sheet) = page_get(&doc, first, crate::PRIVATE_SHEET_KEY) {
            page_set(&mut doc, head, crate::PRIVATE_SHEET_KEY, sheet);
        }
        if matches[pi] {
            for k in ["VP", crate::PRIVATE_CAL_KEY] {
                if let Some(v) = page_get(&doc, first, k) {
                    page_set(&mut doc, head, k, v);
                }
            }
        }
        if !keep_markups {
            continue;
        }
        let Some(old_items) =
            page_dict(&doc, first).and_then(|d| defined(d, "Annots")).and_then(|raw| resolved_arr(&doc, raw)).map(<[Obj]>::to_vec)
        else {
            continue;
        };
        let mut take: Vec<Obj> = Vec::new();
        let mut taken: HashSet<Ref> = HashSet::new();
        for it in &old_items {
            let Some(d) = annot_dict(&doc, it) else { continue };
            let sub = defined(d, "Subtype").and_then(Obj::as_name);
            let ours = defined(d, crate::PRIVATE_LINK_KEY).is_some();
            let markup = sub.is_some_and(|s| MARKUP_SUBTYPES.contains(&s));
            let ours_link = sub == Some("Link") && ours;
            if markup || ours_link {
                take.push(it.clone());
                if let Some(r) = it.as_ref() {
                    taken.insert(r);
                }
            }
        }
        for it in &old_items {
            // a pop-up goes with the markup it belongs to
            let Some(d) = annot_dict(&doc, it) else { continue };
            if defined(d, "Subtype").and_then(Obj::as_name) != Some("Popup") {
                continue;
            }
            if let Some(Obj::Ref(a, b)) = defined(d, "Parent")
                && taken.contains(&(*a, *b))
            {
                take.push(it.clone());
            }
        }
        if take.is_empty() {
            continue;
        }
        let mut push_items: Vec<Obj> = Vec::with_capacity(take.len());
        for it in &take {
            match it {
                Obj::Ref(a, b) => {
                    if let Some(Obj::Dict(d)) = doc.get_mut((*a, *b))
                        && defined(d, "P").is_some()
                    {
                        d.set("P", Obj::Ref(head.0, head.1));
                    }
                    push_items.push(it.clone());
                }
                Obj::Dict(d0) => {
                    let mut d = d0.clone();
                    if defined(&d, "P").is_some() {
                        d.set("P", Obj::Ref(head.0, head.1));
                    }
                    push_items.push(Obj::Dict(d));
                }
                _ => push_items.push(it.clone()),
            }
        }
        let head_annots = page_dict(&doc, head).and_then(|d| defined(d, "Annots").cloned());
        match head_annots {
            Some(Obj::Ref(a, b)) if matches!(doc.get((a, b)), Some(Obj::Arr(_))) => {
                if let Some(Obj::Arr(arr)) = doc.get_mut((a, b)) {
                    arr.extend(push_items);
                }
            }
            Some(Obj::Arr(mut arr)) => {
                arr.extend(push_items);
                page_set(&mut doc, head, "Annots", Obj::Arr(arr));
            }
            _ => page_set(&mut doc, head, "Annots", Obj::Arr(push_items)),
        }
        kept = kept.saturating_add(take.len());
    }
    for &(o, w) in &pairs {
        retarget(&mut doc, olds[o], copies[w]);
    }
    for k in (0..run).rev() {
        remove_page(&mut doc, at_u.saturating_add(copies.len()).saturating_add(k))?;
    }
    let order = order_replace(n as f64, at_u as f64, run as f64, copies.len() as f64);
    relabel(&mut doc, labels, &order);
    let freed = drop_unreachable(&mut doc);
    let out = doc.save();
    Ok(ReplaceResult { bytes: out, count: copies.len(), kept, same_frame: matches.iter().all(|b| *b), freed })
}
