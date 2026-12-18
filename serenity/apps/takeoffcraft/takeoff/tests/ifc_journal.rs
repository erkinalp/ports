//! `history/ifc-journal.js` against the JS module run under node: the plain-data test, the row size, the base and
//! delta copies (with their sizes and commits), the whole fallbacks, the epochs and `recoverIfc` through cc-io-ifc.

use cc_takeoff::ifc_journal::*;
use cc_takeoff::jv::stringify;
use serde_json::json;

const IFC: &str = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition [CoordinationView]'),'2;1');\nFILE_NAME('t.ifc','2026-01-01T00:00:00',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n#1=IFCWALL('id1',$,'Wall',$,$,$,$,$);\n#2=IFCPROJECT('id2',$,'P',$,$,$,$,$,$);\nENDSEC;\nEND-ISO-10303-21;\n";

fn doc_with_edit() -> IfcDoc {
    IfcDoc::new(2, IFC.as_bytes().to_vec())
}

#[test]
fn the_ifc_journal() {
    let bytes = IFC.as_bytes().to_vec();
    let mut doc = IfcDoc::new(1, bytes.clone());
    let mut j = IfcJournal::new();
    let meta = json!({ "name": "T" });
    assert_eq!(j.epoch(Some(&doc), false), "f1");
    assert_eq!(j.epoch(Some(&doc), false), "f1");
    let whole_calls = std::cell::Cell::new(0u32);
    let mut whole = || {
        whole_calls.set(whole_calls.get().saturating_add(1));
        bytes.clone()
    };
    let b = j.base(Some(&doc), false, &mut whole, Some(&meta));
    assert_eq!(b.data["kind"], "ifc-base");
    assert_eq!(b.data["edits"], json!([]));
    assert_eq!(b.data["gone"], json!([]));
    assert_eq!(b.data["bytes"].as_array().map(Vec::len), Some(bytes.len()));
    assert_eq!(b.size, bytes.len() as f64);
    assert_eq!(b.meta, Some(meta.clone()));
    assert_eq!(whole_calls.get(), 0);
    j.commit_base(&b);
    // a changed line, a new line and a gone line
    doc.set(1.0, "IFCWALL", json!(["id1", { "ref": 2 }, "Wall2", null, null, null, null, null]));
    doc.set(3.0, "IFCWALL", json!(["id3", null, "New", null, null, null, null, null]));
    doc.gone.push(2.0);
    let d = j.delta(Some(&doc), false, &mut whole, Some(&meta)).unwrap_or_else(|| panic!("delta"));
    assert_eq!(
        stringify(&d.data),
        r#"{"kind":"ifc-delta","v":1,"set":[[1,"IFCWALL",["id1",{"ref":2},"Wall2",null,null,null,null,null]],[3,"IFCWALL",["id3",null,"New",null,null,null,null,null]]],"unset":[],"goneAdd":[2],"goneDel":[]}"#
    );
    assert_eq!(d.size, 163.0);
    assert_eq!(d.meta, Some(meta.clone()));
    assert_eq!(whole_calls.get(), 0);
    j.commit_delta(&d);
    assert!(j.delta(Some(&doc), false, &mut whole, Some(&meta)).is_none());
    // setting the same line again is a new edit object: it is in the delta (the JS compares by identity)
    doc.set(1.0, "IFCWALL", json!(["id1", { "ref": 2 }, "Wall2", null, null, null, null, null]));
    let d3 = j.delta(Some(&doc), false, &mut whole, Some(&meta)).unwrap_or_else(|| panic!("delta 3"));
    assert_eq!(
        stringify(&d3.data),
        r#"{"kind":"ifc-delta","v":1,"set":[[1,"IFCWALL",["id1",{"ref":2},"Wall2",null,null,null,null,null]]],"unset":[],"goneAdd":[],"goneDel":[]}"#
    );
    assert!(d3.size > 0.0);
    j.commit_delta(&d3);

    // recover the drawn copy (the base with no edits and the first delta)
    let rec = json!({ "data": b.data, "segments": [d.data] });
    let out = recover_ifc(&rec, Some("2026-02-02T00:00:00")).unwrap_or_else(|e| panic!("recover: {e}"));
    let want = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition [CoordinationView]'),'2;1');\nFILE_NAME('t.ifc','2026-02-02T00:00:00',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n#1=IFCWALL('id1',#2,'Wall2',$,$,$,$,$);\n#3=IFCWALL('id3',$,'New',$,$,$,$,$);\nENDSEC;\nEND-ISO-10303-21;\n";
    assert_eq!(String::from_utf8_lossy(&out), want);

    // a base that already holds edits and gone ids
    let mut doc2 = doc_with_edit();
    doc2.set(1.0, "IFCWALL", json!(["id1", { "ref": 2 }, "Wall3", null, null, null, null, null]));
    doc2.gone.push(2.0);
    let mut j2 = IfcJournal::new();
    let mut whole2 = || {
        whole_calls.set(whole_calls.get().saturating_add(1));
        bytes.clone()
    };
    let b2 = j2.base(Some(&doc2), false, &mut whole2, None);
    assert_eq!(stringify(&b2.data["edits"]), r#"[[1,"IFCWALL",["id1",{"ref":2},"Wall3",null,null,null,null,null]]]"#);
    assert_eq!(stringify(&b2.data["gone"]), "[2]");
    assert_eq!(b2.size, 376.0);
    assert_eq!(whole_calls.get(), 0);
    let out2 = recover_ifc(&json!({ "data": b2.data }), Some("2026-02-02T00:00:00")).unwrap_or_else(|e| panic!("recover: {e}"));
    let want2 = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition [CoordinationView]'),'2;1');\nFILE_NAME('t.ifc','2026-02-02T00:00:00',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n#1=IFCWALL('id1',#2,'Wall3',$,$,$,$,$);\nENDSEC;\nEND-ISO-10303-21;\n";
    assert_eq!(String::from_utf8_lossy(&out2), want2);
}

#[test]
fn plain_size_and_whole() {
    assert!(plain(&json!(null)));
    assert!(plain(&json!("x")));
    assert!(plain(&json!(true)));
    assert!(plain(&json!(3)));
    assert!(plain(&json!({ "a": [1, "x", null] })));
    // depth: a primitive at any depth is plain; an array/object deeper than 40 is not
    let mut v = json!(1);
    for _ in 0..40 {
        v = json!([v]);
    }
    assert!(plain(&v));
    v = json!([v]);
    assert!(plain(&v));
    v = json!([v]);
    assert!(!plain(&v));

    let rows = vec![json!([1, "IFCWALL", null]), json!([2, "X", ""]), json!([3, 7, [1, 2]])];
    assert_eq!(size_of(&rows), 24.0 + 7.0 + 24.0 + 1.0 + 24.0 + 5.0);

    // epochs: f<n> per file identity, w<n> for no file or forceWhole
    let doc = IfcDoc::new(5, b"x".to_vec());
    let other = IfcDoc::new(6, b"y".to_vec());
    let mut j = IfcJournal::new();
    assert_eq!(j.epoch(Some(&doc), false), "f1");
    assert_eq!(j.epoch(Some(&doc), true), "w1");
    assert_eq!(j.epoch(Some(&other), false), "f2");
    assert_eq!(j.epoch(None, false), "w2");

    // a line that is not plain: the base is the whole IFC
    let mut bad = IfcDoc::new(7, b"whole".to_vec());
    let mut deep = json!(1);
    for _ in 0..42 {
        deep = json!([deep]);
    }
    bad.set(1.0, "IFCWALL", deep.clone());
    let calls = std::cell::Cell::new(0u32);
    let mut whole = || {
        calls.set(calls.get().saturating_add(1));
        b"whole".to_vec()
    };
    let mut jb = IfcJournal::new();
    let b = jb.base(Some(&bad), false, &mut whole, None);
    assert_eq!(b.data["kind"], "ifc-whole");
    assert_eq!(stringify(&b.data["bytes"]), "[119,104,111,108,101]");
    assert_eq!(b.size, 5.0);
    assert_eq!(calls.get(), 1);

    // a non-plain changed line: the delta is the whole IFC, and its commit records this file's edits
    let mut ok = IfcDoc::new(8, b"abc".to_vec());
    let mut jd = IfcJournal::new();
    let mut whole_ok = || b"abc".to_vec();
    let base = jd.base(Some(&ok), false, &mut whole_ok, None);
    jd.commit_base(&base);
    assert!(jd.delta(Some(&ok), false, &mut whole_ok, None).is_none());
    ok.set(1.0, "IFCWALL", deep);
    let calls2 = std::cell::Cell::new(0u32);
    let mut whole_now = || {
        calls2.set(calls2.get().saturating_add(1));
        b"abc".to_vec()
    };
    let d = jd.delta(Some(&ok), false, &mut whole_now, None).unwrap_or_else(|| panic!("delta"));
    assert_eq!(d.data["kind"], "ifc-whole");
    assert_eq!(calls2.get(), 1);
    jd.commit_delta(&d);
    assert!(jd.delta(Some(&ok), false, &mut whole_ok, None).is_none());
    assert!(jd.delta(Some(&doc), false, &mut whole_ok, None).is_some());

    // a delta with no base of this file is the whole IFC, and stays so until a base is taken
    let mut fresh = IfcDoc::new(9, b"abc".to_vec());
    let mut jf = IfcJournal::new();
    let mut whole_f = || b"abc".to_vec();
    let d = jf.delta(Some(&fresh), false, &mut whole_f, None).unwrap_or_else(|| panic!("delta"));
    assert_eq!(d.data["kind"], "ifc-whole");
    jf.commit_delta(&d);
    let d = jf.delta(Some(&fresh), false, &mut whole_f, None).unwrap_or_else(|| panic!("delta"));
    assert_eq!(d.data["kind"], "ifc-whole");
    jf.commit_delta(&d);
    fresh.set(1.0, "X", json!(1));
    // (no base yet) a delta after an edit is still the whole IFC
    let d = jf.delta(Some(&fresh), false, &mut whole_f, None).unwrap_or_else(|| panic!("delta"));
    assert_eq!(d.data["kind"], "ifc-whole");
}

#[test]
fn recovering_a_whole_copy_and_bad_records() {
    let rec = json!({ "data": { "kind": "ifc-whole", "bytes": IFC.as_bytes().to_vec() } });
    let out = recover_ifc(&rec, Some("2026-02-02T00:00:00")).unwrap_or_else(|e| panic!("recover: {e}"));
    assert_eq!(out, IFC.as_bytes());
    assert_eq!(recover_ifc(&json!({ "data": { "kind": "nope" } }), None), Err("Not an IFC copy.".to_string()));
    let bad = json!({ "data": { "kind": "ifc-whole", "bytes": [] }, "segments": [{ "kind": "nope" }] });
    assert_eq!(recover_ifc(&bad, None), Err("Not an IFC change.".to_string()));
    // a segment that is a whole copy restarts the base's edit state
    let whole_line = json!({ "kind": "ifc-whole", "bytes": IFC.as_bytes().to_vec() });
    let rec = json!({ "data": whole_line, "segments": [whole_line] });
    let out = recover_ifc(&rec, None).unwrap_or_else(|e| panic!("recover: {e}"));
    assert_eq!(out, IFC.as_bytes());
}
