//! `cadset.js` (the pure parts) against the JS module run under node on the same drawing model
//! (tests/data/cadset_*.json): buildSet's sheets, scales and warnings; sheetRefs/placeRef through a layout's viewport
//! (frozen layer, hidden layers, the sheet's own border); toDrawing; cadLinework; sniff; matchXrefs/withXrefs; and
//! openCad's refusals and error messages over a scripted reader.

use cc_takeoff::cadcount::{IndexOpts, count_blocks, index_drawing};
use cc_takeoff::cadset::*;
use cc_takeoff::jv;
use serde_json::{Map, Value, json};

fn cases() -> Value {
    serde_json::from_str(include_str!("data/cadset_cases.json")).unwrap_or(Value::Null)
}
fn exp() -> Value {
    serde_json::from_str(include_str!("data/cadset_expected.json")).unwrap_or(Value::Null)
}
fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}
fn at<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap_or(&Value::Null)
}
fn model() -> Value {
    at(&cases(), "model").clone()
}
fn build(model: &Value, name: &str, hash: &str, size: f64, xrefs: &[(String, &Value)]) -> Value {
    build_set(model, &BuildOpts { name, hash, size, format: "dwg", xrefs })
}
fn norm_sheet(s: &Value) -> Value {
    let mut o = Map::new();
    o.insert("index".into(), at(s, "index").clone());
    o.insert("key".into(), at(s, "key").clone());
    o.insert("name".into(), at(s, "name").clone());
    o.insert("kind".into(), at(s, "kind").clone());
    o.insert("toPage".into(), at(s, "toPage").clone());
    o.insert("width".into(), at(s, "width").clone());
    o.insert("height".into(), at(s, "height").clone());
    if at(s, "kind").as_str() == Some("model") {
        o.insert("k".into(), at(s, "k").clone());
    } else {
        o.insert("ptU".into(), at(s, "ptU").clone());
    }
    let vps: Vec<Value> = at(s, "viewports")
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|v| {
            let mut m = Map::new();
            for k in ["cx", "cy", "w", "h", "vx", "vy", "viewHeight", "twist"] {
                m.insert(k.into(), at(&v, k).clone());
            }
            m.insert("frozen".into(), Value::Array(at(&v, "frozen").as_array().cloned().unwrap_or_default()));
            m.insert("m".into(), at(&v, "m").clone());
            m.insert("rect".into(), at(&v, "rect").clone());
            Value::Object(m)
        })
        .collect();
    o.insert("viewports".into(), Value::Array(vps));
    o.insert("scale".into(), at(s, "scale").clone());
    o.insert("note".into(), at(s, "note").clone());
    o.insert("mixed".into(), at(s, "mixed").clone());
    o.insert("info".into(), at(s, "info").clone());
    Value::Object(o)
}
fn extract(set: &Value) -> (Value, Value) {
    let cad = at(set, "cad");
    let sheets: Vec<Value> = at(cad, "sheets").as_array().cloned().unwrap_or_default().iter().map(norm_sheet).collect();
    let top =
        json!({ "hash": at(set, "hash"), "name": at(set, "name"), "size": at(set, "size"), "pages": at(set, "pages"), "sheets": sheets });
    let c = json!({
        "format": at(cad, "format"),
        "version": at(cad, "version"),
        "release": at(cad, "release"),
        "units": at(cad, "units"),
        "warnings": at(cad, "warnings"),
        "name": at(cad, "name"),
        "xrefs": at(cad, "xrefs"),
        "layers": at(cad, "layers"),
        "layerHandles": at(cad, "layerHandles"),
    });
    (top, c)
}
fn norm_refs(list: &[Value]) -> Value {
    let out: Vec<Value> = list
        .iter()
        .map(|e| {
            let r = at(e, "ref");
            let mut o = Map::new();
            o.insert("id".into(), at(r, "id").clone());
            o.insert("kind".into(), at(r, "kind").clone());
            o.insert("type".into(), at(r, "type").clone());
            o.insert("name".into(), at(r, "name").clone());
            o.insert("layer".into(), at(r, "layer").clone());
            o.insert("x".into(), at(e, "x").clone());
            o.insert("y".into(), at(e, "y").clone());
            Value::Object(o)
        })
        .collect();
    Value::Array(out)
}

#[test]
fn sheets_scales_warnings_and_refs_match_the_js_oracle() {
    let e = exp();
    let m = model();
    let set = build(&m, "cadset.dwg", "h", 123.0, &[]);
    let (top, cad) = extract(&set);
    assert!(same(&top, at(&e, "set")), "the set differs:\n got {}\nwant {}", jv::stringify(&top), jv::stringify(at(&e, "set")));
    assert!(same(&cad, at(&e, "cad")), "the cad record differs:\n got {}\nwant {}", jv::stringify(&cad), jv::stringify(at(&e, "cad")));
    let sheets = at(at(&set, "cad"), "sheets").as_array().cloned().unwrap_or_default();
    assert_eq!(sheets.len(), 3, "Model, K-101, K-102");
    let names: Vec<&str> = sheets.iter().map(|s| s.get("name").and_then(Value::as_str).unwrap_or("")).collect();
    assert_eq!(names, vec!["Model", "K-101", "K-102"]);
    let model_sheet = sheets.first().cloned().unwrap_or(Value::Null);
    assert_eq!(model_sheet.get("width").and_then(Value::as_f64), Some(2048.0));
    assert_eq!(model_sheet.get("k").and_then(Value::as_f64), Some(5.0));
    let scale0 = model_sheet.get("scale").cloned().unwrap_or(Value::Null);
    assert_eq!(scale0.get("label").and_then(Value::as_str), Some("Drawing units (inches)"));
    let k101 = sheets.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(k101.get("width").and_then(Value::as_f64), Some(2592.0));
    assert_eq!(k101.get("height").and_then(Value::as_f64), Some(1728.0));
    let sc = k101.get("scale").cloned().unwrap_or(Value::Null);
    let ft = sc.get("ftPerUnit").and_then(Value::as_f64).unwrap_or(0.0);
    assert!((ft - 2.0 / 72.0).abs() < 1e-12, "1/2\\\" = 1'-0\\\" is 2 ft per paper inch = 2/72 ft per point: {ft}");
    assert_eq!(k101.get("mixed"), Some(&Value::Bool(false)));
    let k102 = sheets.get(2).cloned().unwrap_or(Value::Null);
    assert_eq!(k102.get("scale"), Some(&Value::Null));
    assert_eq!(k102.get("note").and_then(Value::as_str), Some("noviewport"), "a layout with no viewport has no scale");
    assert!(at(at(&set, "cad"), "warnings").as_array().is_some_and(Vec::is_empty));

    // what a sheet shows, through the layout's viewport (frozen layer hidden, the layout's own border placed)
    let ix =
        index_drawing(&m, Some(&IndexOpts { xrefs: Vec::new(), limits: None, override_map: Some(at(at(&set, "cad"), "layerOverride")) }));
    for (i, key) in [(0usize, "refs0"), (1, "refs1"), (2, "refs2")] {
        let sh = sheets.get(i).cloned().unwrap_or(Value::Null);
        let refs = norm_refs(&sheet_refs(&sh, &ix));
        assert!(same(&refs, at(&e, key)), "sheetRefs {key} differs:\n got {}\nwant {}", jv::stringify(&refs), jv::stringify(at(&e, key)));
    }
    let refs1 = sheet_refs(&sheets[1], &ix);
    assert!(
        refs1.iter().all(|e| at(e, "ref").get("layer").and_then(Value::as_str) != Some("A-FROZ")),
        "the frozen layer is not placed on K-101"
    );
    assert!(
        refs1.iter().any(|e| at(e, "ref").get("layer").and_then(Value::as_str) == Some("P-BORDER")),
        "the layout's own border is placed"
    );
    // a layer turned off by the panel stops being drawn (cadLinework) as the file's off layers do
    assert!(!layer_shown(at(&set, "cad"), "A-HIDDEN"));
    assert!(!layer_shown(at(&set, "cad"), "DEFPOINTS"));
    assert!(!layer_shown(at(&set, "cad"), "NOPLOT"));
    assert!(layer_shown(at(&set, "cad"), "A-WALL"));
    assert_eq!(unit_label(at(at(&set, "cad"), "units")), "inches");

    // page → drawing coordinates
    assert!(same(&to_drawing(&sheets[1], 100.0, 200.0), at(&e, "toDrawing1")));
    assert!(same(&to_drawing(&sheets[0], 500.0, 500.0), at(&e, "toDrawing0")));
}

#[test]
fn linework_sniff_xrefs_and_open_cad_match_the_js_oracle() {
    let c = cases();
    let e = exp();
    let m = model();
    let set = build(&m, "cadset.dwg", "h", 123.0, &[]);
    let cad = at(&set, "cad");
    for (i, key) in [(0usize, "linework0"), (1, "linework1")] {
        let lw = cad_linework(cad, i, None);
        let got = json!({ "n": lw.n as f64, "truncated": lw.truncated, "segs": lw.segs });
        assert!(same(&got, at(&e, key)), "cadLinework {i} differs:\n got {}\nwant {}", jv::stringify(&got), jv::stringify(at(&e, key)));
    }
    let lw0 = cad_linework(cad, 0, None);
    assert_eq!(lw0.curve.len(), lw0.n, "one curve byte per segment, all straight");
    assert!(lw0.curve.iter().all(|b| *b == 0));
    let capped = cad_linework(cad, 0, Some(5.0));
    assert_eq!(capped.n, 5, "the max stops the linework");
    assert!(capped.truncated);
    // a hidden layer's linework is left out
    let mut s2 = set.clone();
    s2["cad"]["layerOverride"] = json!({ "A-WALL": false });
    let fewer = cad_linework(at(&s2, "cad"), 0, None);
    assert!(fewer.n < lw0.n, "a layer the panel turned off draws less linework");

    // sniff
    let got_sniff: Vec<Value> = at(&c, "sniff")
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|b| {
            let bytes: Vec<u8> = b.as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_u64().map(|n| n as u8)).collect();
            match sniff(&bytes) {
                Some(k) => Value::String(k.to_string()),
                None => Value::Null,
            }
        })
        .collect();
    assert!(same(&Value::Array(got_sniff), at(&e, "sniff")), "sniff differs");

    // xrefs: matched by the path's file name, loaded through with_xrefs
    let host = at(&c, "host");
    let base = at(&c, "base");
    let host_set = build(host, "host.dwg", &"a".repeat(64), 1.0, &[]);
    let ix0 = index_drawing(host, None);
    let d0 = count_blocks(&ix0, ix0.all(), &json!({ "names": ["DOOR"] }));
    let ex = at(&e, "xref");
    assert_eq!(d0.get("total").and_then(Value::as_f64), at(ex, "ix0Doors").as_f64());
    assert!(same(&Value::Array(ix0.xrefs.clone()), at(ex, "ix0Xrefs")));
    assert!(same(at(at(&host_set, "cad"), "warnings"), at(ex, "ix0Warnings")));
    assert_eq!(at(ex, "ix0Warnings")[0].as_str().map(|s| s.contains("1 linked drawing")), Some(true));
    let other = match_xrefs(host, &[("other.dwg", base)]);
    assert_eq!(other.len(), 0);
    let found = match_xrefs(host, &[("host.dwg", host), ("base.dwg", base)]);
    let keys: Vec<Value> = found.iter().map(|(k, _)| Value::String(k.clone())).collect();
    assert!(
        same(&Value::Array(keys), at(ex, "matchFound")),
        "the xref is found by its path's file name, without the extension and the case"
    );
    let with_x = with_xrefs(&host_set, &found);
    let ix1 = index_drawing(host, Some(&IndexOpts { xrefs: found.clone(), limits: None, override_map: None }));
    let r1 = count_blocks(&ix1, ix1.all(), &json!({ "names": ["DOOR"] }));
    assert_eq!(r1.get("total").and_then(Value::as_f64), at(ex, "ix1Doors").as_f64(), "3 host doors + 5 in the linked drawing");
    assert!(same(&Value::Array(ix1.xrefs.clone()), at(ex, "ix1Xrefs")));
    assert!(same(at(at(&with_x, "cad"), "warnings"), at(ex, "ix1Warnings")), "with the xref loaded the warning is gone");
    let mut points: Vec<String> = r1
        .get("found")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|r| format!("{},{}", jv::to_string(r.get("x")), jv::to_string(r.get("y"))))
        .collect();
    points.sort();
    assert!(same(&json!(points), at(ex, "points")), "the xref's doors sit where the xref is inserted: (100,0) + their own places");
    assert_eq!(with_x.get("hash"), Some(at(ex, "hash")), "the rebuilt set keeps the file's hash");

    // openCad over a scripted reader: the refusals and the messages
    struct Good(Value);
    impl Readers for Good {
        fn dwg(&self, _: &[u8]) -> Result<Value, String> {
            Ok(self.0.clone())
        }
        fn dxf(&self, _: &[u8]) -> Result<Value, String> {
            Ok(self.0.clone())
        }
    }
    struct Boom;
    impl Readers for Boom {
        fn dwg(&self, _: &[u8]) -> Result<Value, String> {
            Err("boom".into())
        }
        fn dxf(&self, _: &[u8]) -> Result<Value, String> {
            Err("boom".into())
        }
    }
    struct Nope;
    impl Readers for Nope {
        fn dwg(&self, _: &[u8]) -> Result<Value, String> {
            Ok(json!({ "nope": 1 }))
        }
        fn dxf(&self, _: &[u8]) -> Result<Value, String> {
            Ok(json!({ "nope": 1 }))
        }
    }
    let hash = "a".repeat(64);
    let mut fake = b"AC1032".to_vec();
    fake.extend(std::iter::repeat_n(b' ', 64));
    let open = at(&e, "open");
    let msg = |k: &str| at(open, k).get("message").and_then(Value::as_str).map(str::to_string);
    let good = open_cad(&fake, "x.dwg", &hash, &Good(m.clone()), &[], None).unwrap_or(Value::Null);
    assert_eq!(good.get("hash").and_then(Value::as_str), Some(hash.as_str()));
    assert_eq!(good.get("pages").and_then(Value::as_array).map(Vec::len), Some(3));
    assert!(same(
        &json!({ "ok": true, "hash": good.get("hash").cloned().unwrap_or(Value::Null), "pages": good.get("pages").and_then(Value::as_array).map(Vec::len) }),
        at(open, "ok")
    ));
    assert_eq!(open_cad(&fake, "x.dwg", &hash, &Boom, &[], None).err(), msg("boom"));
    assert_eq!(open_cad(&fake, "x.dwg", &hash, &Nope, &[], None).err(), msg("nope"));
    assert_eq!(open_cad(&fake, "x.dwg", &hash, &Good(m.clone()), &[], Some(&json!({ "dwgBytes": 10 }))).err(), msg("big"));
    let binary = [b"AutoCAD Binary DXF\r\n\x1a\0".as_slice(), &[b'x'; 100]].concat();
    assert_eq!(open_cad(&binary, "x.dwg", &hash, &Good(m.clone()), &[], None).err(), msg("binary"));
    let notdrawing = vec![7u8; 500];
    assert_eq!(open_cad(&notdrawing, "x.dwg", &hash, &Good(m.clone()), &[], None).err(), msg("notdrawing"));
    let mut pdf = b"%PDF-1.7\n".to_vec();
    pdf.extend(std::iter::repeat_n(b'x', 200));
    assert_eq!(open_cad(&pdf, "x.dwg", &hash, &Good(m.clone()), &[], None).err(), msg("pdf"));
    assert_eq!(open_cad_default(&binary, "x.dwg", &hash).err(), msg("binary"));
    assert!(is_cad_name("plans.DWG") && is_cad_name("a.dxf") && !is_cad_name("a.pdf"));
}
