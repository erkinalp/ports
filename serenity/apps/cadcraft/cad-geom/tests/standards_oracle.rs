//! standards.rs against the JavaScript module (standards.js, CadCraft 0.16.0). `tests/data/standards_oracle.json` was made
//! by running the reference under node on `standards_spec.json` (a small drawing) and `standards_std.json` (a standards file
//! with hostile entries): `node std_oracle.mjs > standards_oracle.json` (the script is kept with the worker's scratch files;
//! it drives standards.js with a stand-in document). Numbers agree to 1e-9.

use cc_cad::Doc;
use cc_cad::doc::MODEL;
use cc_cad_geom::standards::*;
use serde_json::{Value, json};

fn oracle() -> Value {
    serde_json::from_str(include_str!("data/standards_oracle.json")).unwrap()
}
fn spec() -> Value {
    serde_json::from_str(include_str!("data/standards_spec.json")).unwrap()
}
const STD_TEXT: &str = include_str!("data/standards_std.json");

fn same(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            assert!((x - y).abs() < 1e-9, "{path}: {x} vs {y}");
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}: length\n got  {a}\n want {b}");
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                same(p, q, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            assert_eq!(x.len(), y.len(), "{path}: keys\n got  {a}\n want {b}");
            for (k, p) in x {
                match y.get(k) {
                    Some(q) => same(p, q, &format!("{path}.{k}")),
                    None => panic!("{path}: unexpected key {k}"),
                }
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
fn doc() -> Doc {
    let mut d = Doc::new();
    d.load(&spec());
    d
}
fn fval(f: &Finding) -> Value {
    json!({ "key": f.key, "routine": f.routine, "code": f.code, "args": f.args, "ids": f.ids, "fix": f.fix })
}
fn routines(std: &Standards) -> Value {
    Value::Array(std.routines.iter().map(|r| json!({ "id": r.id, "on": r.on && r.id != "audit" })).collect())
}

#[test]
fn the_file() {
    let o = oracle();
    let std = parse_standards(STD_TEXT).unwrap();
    same(&std.to_value(), &o["parse"]["standards"], "parse");
    for (i, src) in [
        "x".repeat(2 * 1024 * 1024 + 1),
        "{".into(),
        "[]".into(),
        r#"{"format":"nope"}"#.into(),
        r#"{"format":"cadcraft-standards","version":2}"#.into(),
        "\u{feff}{\"format\":\"cadcraft-standards\",\"version\":1}".into(),
    ]
    .iter()
    .enumerate()
    {
        let want = &o["parseErrors"][i];
        match parse_standards(src) {
            Err(e) => assert_eq!(want["error"], json!(e), "parse error #{i}"),
            Ok(s) => same(&s.to_value(), &want["standards"], &format!("parse ok #{i}")),
        }
    }
    assert_eq!(write_standards(&std), o["write"].as_str().unwrap());
    same(&clean_standards(&Value::Null).to_value(), &o["cleanEmpty"], "cleanEmpty");
    let r = clean_routines(Some(&json!([{"id":"audit","on":false},{"id":"units","on":0},{"id":"zz"},null,{"id":"units"}])));
    same(&Value::Array(r.iter().map(|x| json!({"id": x.id, "on": x.on})).collect()), &o["routines"], "routines");
    let two = clean_standards(&json!({"name":"Two","units":{"insunits":"mm","lunits":2},"layers":[{"name":"a","color":9},{"name":"New"}],
        "textStyles":[{"name":"rom","font":"x"},{"name":"Z"}],"rules":{"textHeights":[1,2.5],"colorByLayer":false},"blocks":[{"name":"B1","hash":"beef"}]}));
    same(&merge_standards(&[std, two]).to_value(), &o["merge"], "merge");
}

#[test]
fn from_drawing_and_block_prints() {
    let o = oracle();
    let d = doc();
    for (i, row) in o["hashes"].as_array().unwrap().iter().enumerate() {
        let b = d.blocks.get(row[0].as_str().unwrap()).unwrap();
        assert_eq!(json!(block_hash(b)), row[1], "block hash #{i} {}", row[0]);
    }
    let s = standards_from_doc(&d, "From doc", &json!({"colorByLayer": true, "textHeights": [2.5]}), true, None);
    same(&s.to_value(), &o["fromDoc"], "fromDoc");
    let s = standards_from_doc(&d, "", &json!({}), false, None);
    same(&s.to_value(), &o["fromDocNoBlocks"], "fromDocNoBlocks");
}

fn fix_json(r: Result<FixOut, FixError>) -> Value {
    match r {
        Ok(o) => json!({"ok": true, "changed": o.changed, "left": o.left}),
        Err(FixError::Target) => json!({"error": "target"}),
        Err(FixError::Locked) => json!({"error": "locked"}),
        Err(FixError::Gone) => json!({"error": "gone"}),
        Err(FixError::NoFix) => json!({"error": "nofix"}),
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn check_fix_and_record() {
    let o = oracle();
    let std = parse_standards(STD_TEXT).unwrap();
    let mut d = doc();
    let rt = routines(&std);
    let find = |d: &Doc, code: &str, i: usize| check(d, &std, Some(&rt)).0.into_iter().filter(|f| f.code == code).nth(i).unwrap();
    // the findings: every routine but audit (not ported: switched off in the reference's run too)
    let (found, ignored) = check(&d, &std, Some(&rt));
    let got = Value::Array(found.iter().map(fval).collect());
    same(&got, &o["check"]["findings"], "findings");
    assert_eq!(ignored.len(), 0);

    let log = |label: &str| o["log"].as_array().unwrap().iter().find(|l| l["label"] == label).unwrap()["r"].clone();
    let fix_sum = |r: FixAll| json!({"ok": true, "fixed": r.fixed, "changed": r.changed, "left": r.left, "errors": r.errors.iter().map(|e| match e { FixError::Target => "target", FixError::Locked => "locked", FixError::Gone => "gone", _ => "other" }).collect::<Vec<_>>()});
    let f = find(&d, "own-color", 0);
    same(&fix_json(fix(&mut d, &std, &f, None)), &log("fix own-color A"), "own-color A");
    let f = find(&d, "own-color", 0);
    same(&fix_json(fix(&mut d, &std, &f, None)), &log("fix own-color C (locked)"), "own-color C");
    same(&fix_sum(fix_all(&mut d, &std, "own-linetype", Some(&rt), None).unwrap()), &log("fix-all own-linetype"), "own-linetype");
    same(&fix_sum(fix_all(&mut d, &std, "own-lineweight", Some(&rt), None).unwrap()), &log("fix-all own-lineweight"), "own-lineweight");
    same(&fix_sum(fix_all(&mut d, &std, "text-height", Some(&rt), None).unwrap()), &log("fix-all text-height"), "text-height");
    let f = find(&d, "units-lunits", 0);
    same(&fix_json(fix(&mut d, &std, &f, None)), &log("fix units-lunits"), "units-lunits");
    let f = find(&d, "block-unused", 0);
    same(&fix_json(fix(&mut d, &std, &f, None)), &log("fix block-unused"), "block-unused");
    let f = find(&d, "layer-diff", 0);
    same(&fix_json(fix(&mut d, &std, &f, None)), &log("fix layer-diff A"), "layer-diff");
    let f = find(&d, "layer-extra", 1);
    same(&fix_json(fix(&mut d, &std, &f, None)), &log("fix layer-extra D no target"), "layer-extra none");
    same(&fix_json(fix(&mut d, &std, &f, Some("a"))), &log("fix layer-extra D target A"), "layer-extra A");
    let f = find(&d, "layer-extra", 0);
    same(&fix_json(fix(&mut d, &std, &f, Some("D"))), &log("fix layer-extra D target bad"), "layer-extra bad");
    same(&fix_json(fix(&mut d, &std, &f, Some("A"))), &log("fix layer-extra C locked"), "layer-extra locked");
    let nofix =
        Finding { key: String::new(), routine: String::new(), code: "audit".into(), args: Default::default(), ids: vec![], fix: None };
    same(&fix_json(fix(&mut d, &std, &nofix, None)), &log("fix nofix"), "nofix");
    let f = find(&d, "block-changed", 0);
    same(&fix_json(fix(&mut d, &std, &f, None)), &log("fix block-changed"), "block-changed");

    let (after, _) = check(&d, &std, Some(&rt));
    same(&Value::Array(after.iter().map(fval).collect()), &o["check2"], "check after the fixes");

    let first = after[0].clone();
    ignore(&mut d, &first, "me\u{1}", "2026-01-01").unwrap();
    same(&record(&d), &log("ignore"), "ignore");
    let (rest, gone) = check(&d, &std, Some(&rt));
    same(&json!({"n": rest.len(), "ignored": gone.len()}), &log("check after ignore"), "after ignore");
    attach(&mut d, &json!({"name": "Office.ccstandards", "path": "p"})).unwrap();
    attach(&mut d, &json!({"name": "office.ccstandards"})).unwrap();
    attach(&mut d, &json!({"name": "Other"})).unwrap();
    same(&record(&d), &log("attach"), "attach");
    detach(&mut d, "OTHER").unwrap();
    same(&record(&d), &log("detach"), "detach");
    restore(&mut d, &first.key).unwrap();
    same(&record(&d), &log("restore"), "restore");
    detach(&mut d, "office.ccstandards").unwrap();
    same(&record(&d), &log("restore none"), "restore none");
    let mut p = serde_json::Map::new();
    p.insert("standards".into(), json!({"files":[{"name":"  x \u{202a}","path":"q".repeat(2000)},null,5,{"name":"X"}],
        "ignored":[{"key":"k","code":"c".repeat(100),"args":{"a":1,"b":"x","c":null,"d":null,"e":[1],"f":2,"g":3,"h":4,"i":5},"user":"u","date":5},{"key":"k"},{"key":""},null]}));
    d.change("t", |d| d.set_meta(&p)).unwrap();
    // the reference's args hold NaN for "d"; JSON has no NaN, null is skipped the same way
    same(&record(&d), &log("hostile record"), "hostile record");
    p.insert("standards".into(), json!({"files": [], "ignored": []}));
    d.change("t", |d| d.set_meta(&p)).unwrap();
    same(&record(&d), &log("empty record"), "empty record");

    // the drawing afterwards
    let fin = &o["final"];
    let ents: Vec<Value> = d
        .space_entities(MODEL)
        .map(|e| {
            let v = e.to_value();
            json!({"id": e.id, "layer": e.layer, "color": v.get("color").cloned().unwrap_or(Value::Null), "lt": v.get("lt").cloned().unwrap_or(Value::Null),
                "lw": v.get("lw").cloned().unwrap_or(Value::Null), "h": v.get("h").cloned().unwrap_or(Value::Null)})
        })
        .collect();
    same(&Value::Array(ents), &fin["entities"], "final entities");
    let layers: Vec<Value> = d
        .layers
        .values()
        .map(|l| json!({"name": l.name, "color": l.color.to_value(), "linetype": l.linetype, "lineweight": l.lineweight, "plot": l.plot}))
        .collect();
    same(&Value::Array(layers), &fin["layers"], "final layers");
    assert_eq!(json!(d.current.layer), fin["current"]);
    let blocks: Vec<Value> = d
        .blocks
        .values()
        .map(|b| {
            json!({"name": b.name, "layers": b.entities.iter().map(|e| e.layer.clone()).collect::<Vec<_>>(),
            "att": b.attdefs.clone().unwrap_or_default().iter().map(|a| a["layer"].clone()).collect::<Vec<_>>()})
        })
        .collect();
    same(&Value::Array(blocks), &fin["blocks"], "final blocks");
    assert_eq!(d.meta.get("lunits"), fin["meta"].get("lunits"));
}

#[test]
fn fixes_that_need_the_missing_pieces_say_so() {
    let std = parse_standards(STD_TEXT).unwrap();
    let mut d = doc();
    let rt = routines(&std);
    let (found, _) = check(&d, &std, Some(&rt));
    let count = d.undo_stack.len();
    for code in ["linetype-missing", "linetype-diff", "textstyle-diff", "dimstyle-diff"] {
        let f = found.iter().find(|f| f.code == code).unwrap();
        let r = fix(&mut d, &std, f, None);
        assert!(matches!(r, Err(FixError::NeedsLinetypeEdit | FixError::NotPorted)), "{code}: {r:?}");
    }
    assert_eq!(d.undo_stack.len(), count, "a fix that cannot run changes nothing");
}

#[test]
fn hostile_standards_do_not_panic() {
    for t in [
        "",
        "null",
        "{\"format\":\"cadcraft-standards\",\"version\":1,\"layers\":\"x\",\"units\":5,\"rules\":[],\"routines\":{}}",
        "[1,2]",
        "\u{0}",
    ] {
        let _ = parse_standards(t);
    }
    let s = clean_standards(
        &json!({"layers": [{"name": {"a": 1}}, {"name": "\u{1}\u{7f}"}, {"name": "x".repeat(300)}], "linetypes": [{"name": "a", "pattern": vec![1; 65]}]}),
    );
    assert_eq!(s.layers.len(), 2); // "[object Object]" and the 255-unit cut
    assert_eq!(s.layers[1].name.encode_utf16().count(), 255);
    assert!(s.linetypes.is_empty());
}
