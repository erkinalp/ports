//! `report/outline.js` — PDF bookmarks and page links (the pure data/manifest part).
//!
//! The JS module writes through pdf-lib (`writeOutline(lib, pdfDoc, items)` replaces `/Outlines`; `addPageLink`
//! registers a Link annotation on a page). The object graph itself needs pdf-lib's context (`ctx.nextRef`,
//! `ctx.obj`, `ctx.assign`, the page objects' refs) and the catalog/page dictionaries, which this crate does not
//! have; what is ported here is the exact plan the JS builds from the items: the reference numbers allocated in
//! `ctx.nextRef` order, each outline dictionary's fields (Title, Parent, Prev, Next, First, Last, Count, Dest when
//! the page exists) and the root `/Outlines` dictionary, and the Link annotation dictionary of `addPageLink`.
//! Not ported: assigning the objects of that plan into a pdf-lib PDFDocument and setting the catalog's
//! `/Outlines` entry / adding the annotation to a page (the PDF-object graph).
//!
//!   write_outline_plan(items, page_count, first_ref)
//!       → None when items is empty/absent (the JS deletes /Outlines and returns), else the manifest
//!         { root_ref, root: {type, first, last, count}, objects: [{ref, title?, parent?, prev?, next?, first?,
//!           last?, count?, dest_page?}] } in the JS's ctx.assign order (children before their parent, root last)
//!   add_page_link(page_count, page_index, rect, target_index) → the Link annotation fields, or None when either
//!       page is not there (the JS returns false)

use crate::js::to_js_string;
use serde_json::{Map, Value, json};

fn title_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    }
}

struct Ctx {
    pages: usize,
    next: usize,
    objects: Vec<Value>,
}

impl Ctx {
    fn take_ref(&mut self) -> usize {
        let r = self.next;
        self.next = self.next.saturating_add(1);
        r
    }

    /// `build(list, parentRef)` → (refs, total). Sibling refs are allocated first, then each item's children
    /// depth-first, and each object is assigned after its children (the JS order).
    fn build(&mut self, list: &[Value], parent: usize) -> (Vec<usize>, usize) {
        let refs: Vec<usize> = list.iter().map(|_| self.take_ref()).collect();
        let mut total = 0usize;
        for (i, b) in list.iter().enumerate() {
            let children: Vec<Value> = match b.get("children") {
                Some(Value::Array(a)) => a.clone(),
                _ => Vec::new(),
            };
            let (kids_refs, kids_total) = self.build(&children, refs.get(i).copied().unwrap_or(0));
            let mut d = Map::new();
            d.insert("ref".into(), json!(refs.get(i).copied().unwrap_or(0)));
            d.insert("title".into(), Value::String(title_of(b.get("title"))));
            d.insert("parent".into(), json!(parent));
            if i > 0 {
                d.insert("prev".into(), json!(refs.get(i - 1).copied().unwrap_or(0)));
            }
            if i + 1 < list.len() {
                d.insert("next".into(), json!(refs.get(i + 1).copied().unwrap_or(0)));
            }
            if !kids_refs.is_empty() {
                d.insert("first".into(), json!(kids_refs.first().copied().unwrap_or(0)));
                d.insert("last".into(), json!(kids_refs.last().copied().unwrap_or(0)));
                d.insert("count".into(), json!(kids_total));
            }
            let page = b
                .get("page")
                .and_then(Value::as_f64)
                .filter(|p| p.is_finite() && *p == p.trunc())
                .and_then(|p| usize::try_from(p as i64).ok());
            if let Some(pg) = page {
                if pg < self.pages {
                    d.insert("dest_page".into(), json!(pg));
                }
            }
            self.objects.push(Value::Object(d));
            total = total.saturating_add(1).saturating_add(kids_total);
        }
        (refs, total)
    }
}

/// The pure plan of `writeOutline(lib, pdfDoc, items)` for a document with `page_count` pages, allocating
/// references from `first_ref` (pdf-lib's `ctx.nextRef()` sequence). None when `items` is empty/absent.
pub fn write_outline_plan(items: &Value, page_count: usize, first_ref: usize) -> Option<Value> {
    let list: &[Value] = items.as_array().map(Vec::as_slice).unwrap_or(&[]);
    if list.is_empty() {
        return None;
    }
    let mut ctx = Ctx { pages: page_count, next: first_ref, objects: Vec::new() };
    let root_ref = ctx.take_ref();
    let (top_refs, top_total) = ctx.build(list, root_ref);
    let root = json!({
        "type": "Outlines",
        "first": top_refs.first().copied().unwrap_or(0),
        "last": top_refs.last().copied().unwrap_or(0),
        "count": top_total,
    });
    ctx.objects.push(json!({ "ref": root_ref, "root": root }));
    Some(json!({
        "root_ref": root_ref,
        "objects": ctx.objects,
    }))
}

/// The Link annotation `addPageLink(lib, pdfDoc, pageIndex, rect, targetIndex)` registers, or None when either
/// page is missing (the JS returns false). `rect` is `[x0, y0, x1, y1]` in points.
pub fn add_page_link(page_count: usize, page_index: i64, rect: &[f64; 4], target_index: i64) -> Option<Value> {
    if page_index < 0 || target_index < 0 {
        return None;
    }
    if usize::try_from(page_index).ok()? >= page_count || usize::try_from(target_index).ok()? >= page_count {
        return None;
    }
    Some(json!({
        "page": page_index,
        "annotation": {
            "type": "Annot",
            "subtype": "Link",
            "rect": rect,
            "border": [0, 0, 0],
            "dest": { "page": target_index, "fit": "Fit" },
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    fn node_oracle(body: &str) -> Option<Value> {
        let dir = std::env::var("MARKUPCRAFT_JS_REPORT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("/media/erkinalp/SteamLibrary/work/cadcraft-port/js-apps/markupcraft/app/report"));
        if !dir.join("outline.js").is_file() {
            return None;
        }
        let url = format!("file://{}", dir.join("outline.js").display());
        let code = format!(
            "import {{writeOutline, addPageLink}} from '{url}';\nconst N=(s)=>s;\nconst assigns=[]; const pages=[{{ref:'P0',node:{{addAnnot(){{}}}}}},{{ref:'P1',node:{{addAnnot(){{}}}}}},{{ref:'P2',node:{{addAnnot(){{}}}}}}];\nlet next=10; let registered=null;\nconst lib={{PDFName:{{of:N}},PDFHexString:{{fromText:t=>({{title:t}})}},PDFNumber:{{of:n=>({{number:n}})}}}};\nconst pdfDoc={{catalog:{{delete(){{}},set(){{}}}},context:{{nextRef(){{return next++;}},obj(o){{return {{...o,set(k,v){{this[k]=v;}}}};}},assign(ref,o){{assigns.push({{ref,o}});}},register(o){{registered=o;return o;}}}},getPages(){{return pages;}}}};\n{body}\n"
        );
        let out = Command::new("node").args(["--input-type=module", "-e", &code]).output().ok()?;
        if !out.status.success() {
            panic!("node oracle failed: {}", String::from_utf8_lossy(&out.stderr));
        }
        serde_json::from_slice(&out.stdout).ok()
    }

    #[test]
    fn outline_manifest_order_and_links() {
        let items = json!([
            { "title": "One", "page": 0, "children": [ { "title": "One.a", "page": 1 } ] },
            { "title": "Two", "page": 9 }
        ]);
        let p = write_outline_plan(&items, 3, 10).unwrap_or(Value::Null);
        assert_eq!(p["root_ref"], 10);
        // refs: root 10, top 11/12, "One.a" 13; assigned children before parent, root last
        let objs = p["objects"].as_array().cloned().unwrap_or_default();
        assert_eq!(objs.len(), 4);
        assert_eq!(objs[0]["ref"], 13);
        assert_eq!(objs[0]["parent"], 11);
        assert_eq!(objs[0]["dest_page"], 1);
        assert_eq!(objs[1]["ref"], 11);
        assert_eq!(objs[1]["first"], 13);
        assert_eq!(objs[1]["count"], 1);
        assert_eq!(objs[1]["next"], 12);
        assert_eq!(objs[2]["ref"], 12);
        assert_eq!(objs[2]["prev"], 11);
        assert!(objs[2].get("dest_page").is_none());
        assert_eq!(objs[3]["root"]["count"], 3);
        assert!(write_outline_plan(&json!([]), 1, 1).is_none());
        let link = add_page_link(2, 0, &[1.0, 2.0, 3.0, 4.0], 1).unwrap_or(Value::Null);
        assert_eq!(link["annotation"]["subtype"], "Link");
        assert_eq!(link["annotation"]["dest"]["fit"], "Fit");
        assert!(add_page_link(2, 2, &[0.0; 4], 0).is_none());
        let items2 = json!([
            { "title": "One", "page": 0, "children": [ { "title": "One.a", "page": 1, "children": [ { "title": "One.a.i", "page": 0 } ] } ] },
            { "title": "Two", "page": -1 },
            { "title": "Three", "page": 2, "children": [] }
        ]);
        let p2 = write_outline_plan(&items2, 3, 10).unwrap_or(Value::Null);
        let body = format!(
            "const items={items};\nwriteOutline(lib,pdfDoc,items);\nconst objects=assigns.map(({{ref,o}})=>{{\n if(o.Type==='Outlines') return {{ref,root:{{type:'Outlines',first:o.First,last:o.Last,count:o.Count.number}}}};\n const e={{ref,title:o.Title.title,parent:o.Parent}};\n if(o.Prev!==undefined)e.prev=o.Prev;\n if(o.Next!==undefined)e.next=o.Next;\n if(o.First!==undefined)e.first=o.First;\n if(o.Last!==undefined)e.last=o.Last;\n if(o.Count!==undefined)e.count=o.Count.number;\n if(o.Dest!==undefined)e.dest_page=pages.findIndex(p=>p.ref===o.Dest[0]);\n return e;\n}});\nconst ok=addPageLink(lib,pdfDoc,0,[1,2,3,4],1);\nconst link=ok?{{page:0,annotation:{{type:registered.Type,subtype:registered.Subtype,rect:registered.Rect,border:registered.Border,dest:{{page:1,fit:registered.Dest[1]}}}}}}:null;\nconsole.log(JSON.stringify({{root_ref:10,objects,link}}));",
            items = serde_json::to_string(&items2).unwrap_or_default()
        );
        if let Some(o) = node_oracle(&body) {
            assert_eq!(p2["root_ref"], o["root_ref"]);
            assert_eq!(p2["objects"], o["objects"]);
            let link2 = add_page_link(3, 0, &[1.0, 2.0, 3.0, 4.0], 1).unwrap_or(Value::Null);
            assert_eq!(link2["page"], o["link"]["page"]);
            assert_eq!(link2["annotation"]["type"], o["link"]["annotation"]["type"]);
            assert_eq!(link2["annotation"]["subtype"], o["link"]["annotation"]["subtype"]);
            assert_eq!(link2["annotation"]["border"], o["link"]["annotation"]["border"]);
            assert_eq!(link2["annotation"]["dest"], o["link"]["annotation"]["dest"]);
            let lr = link2["annotation"]["rect"].as_array().cloned().unwrap_or_default();
            let rr = o["link"]["annotation"]["rect"].as_array().cloned().unwrap_or_default();
            assert_eq!(lr.len(), rr.len());
            for (a, b) in lr.iter().zip(rr.iter()) {
                assert_eq!(a.as_f64(), b.as_f64());
            }
        }
    }
}
