//! `report/outline.js`'s pdf-lib object graph half: write `/Outlines` from the pure `write_outline_plan`, and add a
//! Link annotation to a page from `add_page_link`. The plan (reference numbers, sibling order, counts, destinations)
//! is `cc_markup::report_outline`'s; this module only registers the objects into a `LibDoc`.

use crate::libdoc::LibDoc;
use crate::obj::{Dict, Obj};
use serde_json::Value;

fn ref_n(v: Option<&Value>) -> Option<u32> {
    v.and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok())
}

fn put_num(d: &mut Dict, k: &str, v: Option<&Value>) {
    if let Some(n) = v.and_then(Value::as_f64) {
        d.set(k, Obj::num(n));
    }
}

fn put_ref(d: &mut Dict, k: &str, v: Option<&Value>) {
    if let Some(n) = ref_n(v) {
        if n != 0 {
            d.set(k, Obj::Ref(n, 0));
        }
    }
}

/// Write (or clear) the catalog's `/Outlines` from the plan. Returns the root reference, or None when items are empty
/// and the entry was removed.
pub fn write_outline_pdf(doc: &mut LibDoc, items: &Value) -> Option<u32> {
    let root_ref = doc.root_ref()?;
    if items.as_array().is_none_or(Vec::is_empty) {
        if let Some(cat) = doc.get_mut(root_ref).and_then(Obj::as_dict_mut) {
            cat.delete("Outlines");
        }
        return None;
    }
    let first = doc.largest.saturating_add(1);
    let pages = doc.pages();
    let plan = cc_markup::report_outline::write_outline_plan(items, pages.len(), first as usize)?;
    let root = ref_n(plan.get("root_ref"))?;
    let objects = plan.get("objects").and_then(Value::as_array).cloned().unwrap_or_default();
    for o in &objects {
        let r = ref_n(o.get("ref"))?;
        if let Some(rootd) = o.get("root") {
            let mut d = Dict::new();
            d.set("Type", Obj::name("Outlines"));
            put_ref(&mut d, "First", rootd.get("first"));
            put_ref(&mut d, "Last", rootd.get("last"));
            put_num(&mut d, "Count", rootd.get("count"));
            doc.put((r, 0), Obj::Dict(d));
            continue;
        }
        let mut d = Dict::new();
        d.set("Title", Obj::hex_text(o.get("title").and_then(Value::as_str).unwrap_or("")));
        put_ref(&mut d, "Parent", o.get("parent"));
        put_ref(&mut d, "Prev", o.get("prev"));
        put_ref(&mut d, "Next", o.get("next"));
        put_ref(&mut d, "First", o.get("first"));
        put_ref(&mut d, "Last", o.get("last"));
        put_num(&mut d, "Count", o.get("count"));
        if let Some(pg) = o.get("dest_page").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok())
            && let Some(pref) = pages.get(pg)
        {
            d.set("Dest", Obj::Arr(vec![Obj::Ref(pref.0, pref.1), Obj::name("Fit")]));
        }
        doc.put((r, 0), Obj::Dict(d));
    }
    if let Some(cat) = doc.get_mut(root_ref).and_then(Obj::as_dict_mut) {
        cat.set("Outlines", Obj::Ref(root, 0));
    }
    Some(root)
}

/// `addPageLink(lib, pdfDoc, pageIndex, rect, targetIndex)`: register a Link annotation on `page_index` pointing at
/// `target_index`. Returns false when either page does not exist.
pub fn add_page_link_pdf(doc: &mut LibDoc, page_index: usize, rect: [f64; 4], target_index: usize) -> bool {
    let pages = doc.pages();
    let (Some(page_ref), Some(target_ref)) = (pages.get(page_index), pages.get(target_index)) else { return false };
    let plan = cc_markup::report_outline::add_page_link(
        pages.len(),
        i64::try_from(page_index).unwrap_or(i64::MAX),
        &rect,
        i64::try_from(target_index).unwrap_or(i64::MAX),
    );
    let Some(plan) = plan else { return false };
    let Some(ann) = plan.get("annotation").and_then(Value::as_object) else { return false };
    let mut d = Dict::new();
    d.set("Type", Obj::name("Annot"));
    d.set("Subtype", Obj::name("Link"));
    if let Some(a) = ann.get("rect").and_then(Value::as_array) {
        let r: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
        if r.len() == 4 {
            d.set("Rect", Obj::nums(&r));
        }
    }
    if let Some(a) = ann.get("border").and_then(Value::as_array) {
        let r: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
        d.set("Border", Obj::nums(&r));
    }
    d.set("Dest", Obj::Arr(vec![Obj::Ref(target_ref.0, target_ref.1), Obj::name("Fit")]));
    let ar = doc.next_ref();
    doc.put(ar, Obj::Dict(d));
    let Some(pd) = doc.get_mut(*page_ref).and_then(Obj::as_dict_mut) else { return false };
    let mut annots: Vec<Obj> = pd.get("Annots").map(|o| doc_lookup_array_static(o)).unwrap_or_default();
    annots.push(Obj::Ref(ar.0, ar.1));
    pd.set("Annots", Obj::Arr(annots));
    true
}

fn doc_lookup_array_static(o: &Obj) -> Vec<Obj> {
    match o {
        Obj::Arr(a) => a.clone(),
        _ => Vec::new(),
    }
}
