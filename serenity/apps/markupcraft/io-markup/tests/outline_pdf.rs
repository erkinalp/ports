//! `report/outline.js`'s PDF object graph half over a hand-built document.

use cc_io_markup::libdoc::LibDoc;
use cc_io_markup::obj::{Dict, Obj};
use cc_io_markup::outline_pdf::{add_page_link_pdf, write_outline_pdf};
use serde_json::json;

fn d(keys: &[(&str, Obj)]) -> Obj {
    Obj::Dict(Dict(keys.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()))
}

fn doc() -> LibDoc {
    let mut doc = LibDoc::default();
    doc.header = (1, 7);
    doc.objects.insert((1, 0), d(&[("Type", Obj::name("Catalog")), ("Pages", Obj::Ref(2, 0))]));
    doc.objects.insert(
        (2, 0),
        d(&[("Type", Obj::name("Pages")), ("Kids", Obj::Arr(vec![Obj::Ref(3, 0), Obj::Ref(4, 0)])), ("Count", Obj::num(2.0))]),
    );
    doc.objects
        .insert((3, 0), d(&[("Type", Obj::name("Page")), ("Parent", Obj::Ref(2, 0)), ("MediaBox", Obj::nums(&[0.0, 0.0, 100.0, 100.0]))]));
    doc.objects
        .insert((4, 0), d(&[("Type", Obj::name("Page")), ("Parent", Obj::Ref(2, 0)), ("MediaBox", Obj::nums(&[0.0, 0.0, 100.0, 100.0]))]));
    doc.largest = 4;
    doc.root = Some(Obj::Ref(1, 0));
    doc
}

#[test]
fn outline_and_page_link_objects_are_written() {
    let mut doc = doc();
    let items = json!([{ "title": "One", "page": 0, "children": [{ "title": "One.a", "page": 1 }] }]);
    let root = write_outline_pdf(&mut doc, &items).unwrap();
    let cat = doc.get((1, 0)).unwrap().as_dict().unwrap();
    assert_eq!(cat.get("Outlines"), Some(&Obj::Ref(root, 0)));
    let rootd = doc.get((root, 0)).unwrap().as_dict().unwrap();
    assert_eq!(rootd.get("Type"), Some(&Obj::name("Outlines")));
    assert!(rootd.get("First").is_some() && rootd.get("Last").is_some());
    // adding a page link registers an annotation on page 0 pointing at page 1
    assert!(add_page_link_pdf(&mut doc, 0, [1.0, 2.0, 3.0, 4.0], 1));
    let page = doc.get((3, 0)).unwrap().as_dict().unwrap();
    let annots = page.get("Annots").unwrap().as_arr().unwrap();
    assert_eq!(annots.len(), 1);
    let ar = annots[0].as_ref().unwrap();
    let ann = doc.get(ar).unwrap().as_dict().unwrap();
    assert_eq!(ann.get("Subtype"), Some(&Obj::name("Link")));
    assert!(ann.get("Dest").is_some());
}
