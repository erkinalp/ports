//! `content-clip.js`'s PDF side (MRK-004): `isolateState` and `copyContent` against the `base-*.pdf` fixtures.

use cc_io_markup::base_content::{PathSeg, read_page};
use cc_io_markup::base_edit::{
    Added, AddedPath, BaseEdit, BaseState, ShownItem, ShownKind, build_working, clean_base, copy_content, is_empty_base, isolate_state,
    shown,
};
use cc_io_markup::libdoc::LibDoc;
use cc_markup::content_clip::{clean_content_clip, paste_content};
use cc_markup::imagestamp::b64_decode;
use serde_json::{Value, json};
use std::path::PathBuf;

fn data_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(data_path(name)).expect("fixture")
}

fn item_of<'a>(list: &'a [ShownItem], kind: ShownKind) -> &'a ShownItem {
    list.iter().find(|it| it.kind == kind).expect("an item of that kind")
}

#[test]
fn isolate_state_takes_out_everything_not_selected() {
    let bytes = fixture("base-content-1.pdf");
    let doc = LibDoc::parse(&bytes).unwrap();
    let pc = read_page(&doc, 0).unwrap();
    let list = shown(&pc, None, &["shape", "picture", "text"]);
    let shape = item_of(&list, ShownKind::Shape);
    let pic = item_of(&list, ShownKind::Picture);
    // the page's edits: one colour change on the selected shape, one move on another object, one added path, one
    // pasted item (only the items whose key is wanted stay)
    let mut st = BaseState::default();
    let mut edit = BaseEdit::default();
    edit.stroke = Some("#ff0000".into());
    st.o.insert(shape.key.clone(), edit);
    let mut added_path = AddedPath {
        id: "a1".into(),
        d: vec![PathSeg::Move(0.0, 0.0), PathSeg::Line(10.0, 10.0)],
        stroke: Some("#000000".into()),
        fill: None,
        lw: Some(1.0),
        cap: None,
        join: None,
        dash: None,
        even_odd: false,
    };
    let keep_path = Added::Path(added_path.clone());
    added_path.id = "a2".into();
    let drop_path = Added::Path(added_path);
    st.add = vec![keep_path, drop_path];

    let iso = isolate_state(&pc, &st, &[shape.key.clone(), "a:a1".into()]);
    // the selected shape keeps its edit and gains no `del`
    let e = iso.o.get(&shape.key).expect("selected edit kept");
    assert_eq!(e.stroke.as_deref(), Some("#ff0000"));
    assert!(!e.del);
    // every other leaf (the picture) is deleted; clip paths stay (they cut what they always cut)
    let pe = iso.o.get(&pic.key).expect("the picture is taken out");
    assert!(pe.del);
    for o in &pc.objects {
        if o.kind == cc_io_markup::base_content::ObjectKind::Path && o.clip.is_some() {
            assert!(!iso.o.get(&o.key).is_some_and(|e| e.del), "clip path {} stays", o.key);
        }
    }
    // only the wanted added item stays
    assert_eq!(iso.add.len(), 1);
    assert_eq!(iso.add[0].id(), "a1");
    // cleanBase accepts the isolated state as a non-empty state
    assert!(!is_empty_base(Some(&clean_base(&iso.to_json()))));
}

#[test]
fn copy_content_makes_a_one_page_pdf_and_pastes_back() {
    let bytes = fixture("base-content-1.pdf");
    let doc = LibDoc::parse(&bytes).unwrap();
    let pc = read_page(&doc, 0).unwrap();
    let list = shown(&pc, None, &["shape", "picture", "text"]);
    let shape = item_of(&list, ShownKind::Shape);
    let text = item_of(&list, ShownKind::Text);
    let items = [shape, text];
    let st = BaseState::default();
    let clip = copy_content(&bytes, 0, &pc, &st, &items, "tab-1", "f1:0", 0.0, 1_791_806_400_000.0).expect("a clip");
    assert_eq!(clip.get("format").and_then(Value::as_str), Some("markupcraft-content-clip"));
    assert_eq!(clip.get("v").and_then(Value::as_i64), Some(1));
    assert_eq!(clip.get("n").and_then(Value::as_i64), Some(2));
    assert_eq!(clip.get("source").and_then(Value::as_str), Some("tab-1"));
    assert_eq!(clip.get("sheet").and_then(Value::as_str), Some("f1:0"));
    assert_eq!(clip.get("kinds"), Some(&json!({"shape": 1, "text": 1})));
    // box = the union of the items' boxes, padded by half the widest stroke + 0.5
    let pad = items.iter().map(|it| if it.lw == 0.0 || it.lw.is_nan() { 0.0 } else { it.lw } / 2.0 + 0.5).fold(f64::NEG_INFINITY, f64::max);
    let box_: Vec<f64> = clip.get("box").and_then(Value::as_array).unwrap().iter().filter_map(Value::as_f64).collect();
    assert!((box_[0] - (shape.box_[0].min(text.box_[0]) - pad)).abs() < 1e-9);
    assert!((box_[1] - (shape.box_[1].min(text.box_[1]) - pad)).abs() < 1e-9);
    assert!((box_[2] - (shape.box_[2].max(text.box_[2]) + pad)).abs() < 1e-9);
    assert!((box_[3] - (shape.box_[3].max(text.box_[3]) + pad)).abs() < 1e-9);
    // the clip passes the untrusted-input check
    let clean = clean_content_clip(&clip).expect("clean clip");
    assert_eq!(clean.get("pdf"), clip.get("pdf"));
    // the copied page: one page, /MediaBox the box, /Rotate 0, no /Annots, fonts and pictures carried along
    let pdf = b64_decode(clean.get("pdf").and_then(Value::as_str).unwrap());
    assert!(pdf.starts_with(b"%PDF-"));
    let out = LibDoc::parse(&pdf).expect("the clip's pdf parses");
    let pages = out.pages();
    assert_eq!(pages.len(), 1);
    let pd = out.get(pages[0]).and_then(|o| o.as_dict()).expect("a page dict");
    assert!(pd.get("Annots").is_none());
    match pd.get("MediaBox").map(|o| out.lookup(o)) {
        Some(cc_io_markup::obj::Obj::Arr(a)) => {
            let v: Vec<f64> = a.iter().filter_map(|x| x.as_num()).collect();
            assert_eq!(v.len(), 4);
            assert!((v[0] - box_[0]).abs() < 1e-9 && (v[1] - box_[1]).abs() < 1e-9);
            assert!((v[2] - (box_[2] - box_[0])).abs() < 1e-9 && (v[3] - (box_[3] - box_[1])).abs() < 1e-9);
        }
        other => panic!("MediaBox = {other:?}"),
    }
    assert!(matches!(pd.get("Rotate"), Some(cc_io_markup::obj::Obj::Num(n)) if *n == 0.0));
    // paste it back into the page: an `add` item of kind pdf, and the working copy writes it as a form XObject
    let pasted = paste_content(&clean, Some(90.0), None, Some([100.0, 200.0]), "p1").expect("an add item");
    assert_eq!(pasted.get("kind").and_then(Value::as_str), Some("pdf"));
    let add = cc_io_markup::base_edit::clean_pasted(&pasted, 0).expect("clean pasted");
    let next = cc_io_markup::base_edit::with_added(Some(&st), &[Added::Pdf(add)]);
    let w = build_working(&bytes, &[(0, next)]).expect("a working copy");
    assert!(w.refused.is_empty(), "refused: {:?}", w.refused);
    assert_ne!(w.bytes, bytes);
}

#[test]
fn copy_content_refuses_empty_unreadable_and_blocked() {
    let bytes = fixture("base-content-1.pdf");
    let doc = LibDoc::parse(&bytes).unwrap();
    let pc = read_page(&doc, 0).unwrap();
    let list = shown(&pc, None, &["shape"]);
    let st = BaseState::default();
    assert_eq!(copy_content(&bytes, 0, &pc, &st, &[], "", "", 0.0, 0.0).unwrap_err(), "empty");
    // bytes that are not a PDF refuse as unreadable (a dry run of the same copy)
    let shape = item_of(&list, ShownKind::Shape);
    assert_eq!(copy_content(b"not a pdf", 0, &pc, &st, &[shape], "", "", 0.0, 0.0).unwrap_err(), "unreadable");
    // an encrypted file refuses with its blocker
    let enc = fixture("base-encrypted.pdf");
    assert_eq!(copy_content(&enc, 0, &pc, &st, &[shape], "", "", 0.0, 0.0).unwrap_err(), "encrypted");
}
