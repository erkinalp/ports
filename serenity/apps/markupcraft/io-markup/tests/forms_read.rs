//! `forms.js`'s `readForm` over a hand-built AcroForm document.

use cc_io_markup::forms_read::read_form;
use cc_io_markup::libdoc::LibDoc;
use cc_io_markup::obj::{Dict, Obj, Stream};
use serde_json::json;

fn d(keys: &[(&str, Obj)]) -> Obj {
    Obj::Dict(Dict(keys.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()))
}

#[test]
fn read_form_reads_a_text_field_and_its_widget() {
    let mut doc = LibDoc::default();
    doc.header = (1, 7);
    doc.objects.insert((1, 0), d(&[("Type", Obj::name("Catalog")), ("Pages", Obj::Ref(2, 0)), ("AcroForm", Obj::Ref(6, 0))]));
    doc.objects.insert((2, 0), d(&[("Type", Obj::name("Pages")), ("Kids", Obj::Arr(vec![Obj::Ref(3, 0)])), ("Count", Obj::num(1.0))]));
    doc.objects.insert(
        (3, 0),
        d(&[
            ("Type", Obj::name("Page")),
            ("Parent", Obj::Ref(2, 0)),
            ("MediaBox", Obj::nums(&[0.0, 0.0, 200.0, 100.0])),
            ("Annots", Obj::Arr(vec![Obj::Ref(4, 0)])),
        ]),
    );
    doc.objects.insert(
        (4, 0),
        d(&[
            ("Type", Obj::name("Annot")),
            ("Subtype", Obj::name("Widget")),
            ("Rect", Obj::nums(&[10.0, 10.0, 100.0, 30.0])),
            ("FT", Obj::name("Tx")),
            ("T", Obj::lit("name")),
            ("V", Obj::lit("Ada")),
            ("AP", d(&[("N", Obj::Ref(5, 0))])),
        ]),
    );
    doc.objects.insert((5, 0), Obj::Stream(Box::new(Stream { dict: Dict::new(), data: Vec::new() })));
    doc.objects.insert((6, 0), d(&[("Fields", Obj::Arr(vec![Obj::Ref(4, 0)]))]));
    doc.largest = 6;
    doc.root = Some(Obj::Ref(1, 0));
    let r = read_form(&doc).unwrap();
    assert_eq!(r["fields"][0]["name"], json!("name"));
    assert_eq!(r["fields"][0]["type"], json!("text"));
    assert_eq!(r["fields"][0]["value"], json!("Ada"));
    assert_eq!(r["fields"][0]["widgets"][0]["page"], json!(0));
    assert_eq!(r["fields"][0]["widgets"][0]["id"], json!("4R"));
    assert_eq!(r["fields"][0]["widgets"][0]["rect"], json!([10.0, 10.0, 100.0, 30.0]));
    assert_eq!(r["byWidget"]["4R"], json!({"field": 0, "widget": 0}));
}

#[test]
fn fill_form_sets_a_text_value() {
    use cc_io_markup::forms_write::fill_form;
    let mut doc = LibDoc::default();
    doc.header = (1, 7);
    doc.objects.insert((1, 0), d(&[("Type", Obj::name("Catalog")), ("Pages", Obj::Ref(2, 0)), ("AcroForm", Obj::Ref(6, 0))]));
    doc.objects.insert((2, 0), d(&[("Type", Obj::name("Pages")), ("Kids", Obj::Arr(vec![Obj::Ref(3, 0)])), ("Count", Obj::num(1.0))]));
    doc.objects.insert(
        (3, 0),
        d(&[
            ("Type", Obj::name("Page")),
            ("Parent", Obj::Ref(2, 0)),
            ("MediaBox", Obj::nums(&[0.0, 0.0, 200.0, 100.0])),
            ("Annots", Obj::Arr(vec![Obj::Ref(4, 0)])),
        ]),
    );
    doc.objects.insert(
        (4, 0),
        d(&[
            ("Type", Obj::name("Annot")),
            ("Subtype", Obj::name("Widget")),
            ("Rect", Obj::nums(&[10.0, 10.0, 100.0, 30.0])),
            ("FT", Obj::name("Tx")),
            ("T", Obj::lit("name")),
            ("V", Obj::lit("Ada")),
        ]),
    );
    doc.objects.insert((6, 0), d(&[("Fields", Obj::Arr(vec![Obj::Ref(4, 0)]))]));
    doc.largest = 6;
    doc.root = Some(Obj::Ref(1, 0));
    let edits = vec![("name".to_string(), json!("Grace"))];
    let (filled, failed) = fill_form(&mut doc, &edits);
    assert_eq!((filled, failed.len()), (1, 0));
    let r = read_form(&doc).unwrap();
    assert_eq!(r["fields"][0]["value"], json!("Grace"));
    let acro = doc.get((6, 0)).and_then(|o| o.as_dict()).and_then(|d| d.get("NeedAppearances"));
    assert_eq!(acro, Some(&Obj::Bool(true)));
}
