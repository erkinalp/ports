//! classes.rs against the JavaScript module (classes.js, CadCraft 0.16.0). `tests/data/classes_oracle.json` was made by
//! running the reference under node on the inputs below: `node classes_oracle.mjs > classes_oracle.json` (the script is
//! kept with the worker's scratch files; it drives classes.js with a small stand-in document). Numbers agree to 1e-9.

use cc_cad::Doc;
use cc_cad::Entity;
use cc_cad::classes::*;
use cc_cad::doc::MODEL;
use serde_json::{Value, json};

fn oracle() -> Value {
    serde_json::from_str(include_str!("data/classes_oracle.json")).unwrap()
}
fn e(v: Value) -> Entity {
    Entity::from_value(&v)
}
/// JSON equality with numbers to 1e-9.
fn same(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            assert!((x - y).abs() < 1e-9, "{path}: {x} vs {y}");
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}: length {a} vs {b}");
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                same(p, q, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            assert_eq!(x.len(), y.len(), "{path}: keys {a} vs {b}");
            for (k, p) in x {
                same(p, y.get(k).unwrap_or(&Value::Null), &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
fn recs(v: &[ClassRec]) -> Value {
    Value::Array(v.iter().map(ClassRec::to_value).collect())
}
fn sample_records() -> Vec<Value> {
    vec![
        json!({"name":"A"}),
        json!({"name":"a","color":"#ABCDEF","lw":0.254,"lt":" Dashed ","fill":5,"textStyle":"S","visible":false,"auto":true}),
        json!({"name":"B","color":300,"lw":3,"fill":"#12345","lt":"   "}),
        json!({"name":"C","color":1.5,"lw":0.005,"lt":"\u{1}"}),
        json!({"name":"D","lw":2.11}),
        json!({"name":"E","lw":"1"}),
        Value::Null,
        json!(5),
        json!({}),
        json!({"name":"F","color":255,"lw":0.125}),
        json!({"name":"G","color":0}),
        json!({"name":"h","visible":0,"auto":1}),
    ]
}

#[test]
fn names_records_and_entities() {
    let o = oracle();
    let long = "x".repeat(256);
    let ok255 = "x".repeat(255);
    let names: Vec<Value> = vec![
        json!("Walls - Ext"),
        json!("none"),
        json!("NONE"),
        json!(" a  b - c "),
        json!("a--b"),
        json!(""),
        json!(long),
        json!(ok255),
        json!("Ünï-çode"),
        json!("a\u{1}b"),
        json!(5),
        Value::Null,
        json!({}),
        json!("A-"),
        json!("-A"),
        json!("a\u{a0} b"),
    ];
    for (i, n) in names.iter().enumerate() {
        let want = &o["cleanName"][i][1];
        let got = clean_name_value(n).map_or(Value::Null, Value::String);
        assert_eq!(&got, want, "cleanName #{i}");
    }
    for row in o["parent"].as_array().unwrap() {
        let n = row[0].as_str().unwrap();
        assert_eq!(parent_of(n).map_or(Value::Null, Value::String), row[1], "parentOf {n}");
        assert_eq!(json!(depth(n)), row[2], "depth {n}");
    }
    for row in o["isUnder"].as_array().unwrap() {
        assert_eq!(json!(is_under(row[0].as_str().unwrap(), row[1].as_str().unwrap())), row[2]);
    }
    let rs = sample_records();
    for (i, r) in rs.iter().enumerate() {
        same(&clean_class(r).map_or(Value::Null, |c| c.to_value()), &o["cleanClass"][i], &format!("cleanClass #{i}"));
    }
    same(&recs(&clean_classes(&rs)), &o["cleanClasses"], "cleanClasses");
    same(&recs(&clean_classes(&[])), &o["cleanClassesEmpty"], "empty");
    // entities
    let xe = |xd: Value| e(json!({"type":"line","x1":0,"y1":0,"x2":1,"y2":1,"xd":xd}));
    let ents = vec![
        e(json!({"type":"line","x1":0,"y1":0,"x2":1,"y2":1})),
        xe(json!({"CADCRAFT_CLASS":[[1000,"Walls - Ext"],[1070,3]]})),
        xe(json!({"CADCRAFT_CLASS":[[1070,"7"],[1000,"none"]]})),
        xe(json!({"CADCRAFT_CLASS":[[1000,"a\\U+00e9b"],[1070,99]]})),
        xe(json!({"CADCRAFT_CLASS":"x"})),
        xe(json!({"cadcraft_class":[[1000,"A"]]})),
        xe(json!({"CADCRAFT_CLASS":[[1000,5],[1070,-1]]})),
        xe(json!({"CADCRAFT_CLASS":[[1000,"A"],[1070,4294967297u64]]})),
        xe(json!({"CADCRAFT_CLASS":[[1000,"A"],[1070,31.9]]})),
    ];
    for (i, en) in ents.iter().enumerate() {
        assert_eq!(json!(class_of(en)), o["classOf"][i][0], "classOf #{i}");
        assert_eq!(json!(by_class_of(en)), o["classOf"][i][1], "byClassOf #{i}");
    }
    // withClass
    let line = || e(json!({"type":"line","x1":0,"y1":0,"x2":1,"y2":1,"id":1}));
    let with_other = e(json!({"type":"line","x1":0,"y1":0,"x2":1,"y2":1,"id":1,"xd":{"OTHER":[[1000,"q"]]}}));
    let both = e(json!({"type":"line","x1":0,"y1":0,"x2":1,"y2":1,"xd":{"CADCRAFT_CLASS":[[1000,"A"]],"OTHER":[[1000,"q"]]}}));
    let cases: Vec<(Entity, &str, Option<i64>)> = vec![
        (line(), "A", None),
        (line(), "none", Some(0)),
        (with_other, "none", Some(0)),
        (ents[1].clone(), "B ", None),
        (ents[1].clone(), "None", Some(0)),
        (ents[1].clone(), "None", Some(99)),
        (both, "x-y", Some(5)),
        (line(), "", Some(1)),
    ];
    for (i, (en, n, f)) in cases.iter().enumerate() {
        let got = with_class(en, n, *f).to_value();
        let want = &o["withClass"][i];
        assert_eq!(got.get("xd"), want.get("xd"), "withClass #{i}");
    }
}

fn build() -> Doc {
    let mut d = Doc::new();
    d.add_layer(&json!({"name":"L1","color":3,"linetype":"Dashed","lineweight":0.5}));
    let g = |extra: Value| {
        let mut v = json!({"type":"line","x1":0,"y1":0,"x2":1,"y2":1,"layer":"0"});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        e(v)
    };
    let cl = |n: &str, by: Option<i64>| {
        let mut it = vec![json!([1000, n])];
        if let Some(b) = by {
            it.push(json!([1070, b]));
        }
        json!({"xd":{"CADCRAFT_CLASS": it}})
    };
    let sheet = d.new_space();
    d.layouts.push(cc_cad::doc::Layout { name: "Sheet1".into(), paper: Default::default(), space: sheet });
    d.change("setup", |d| {
        d.add(g(json!({})))?;
        d.add(g(cl("Walls-Ext-Brick", None)))?;
        let mut third = cl("Walls-Int", Some(31));
        third["color"] = json!(5);
        d.add(g(third))?;
        d.add(e(json!({"type":"viewport","x":0,"y":0,"w":10,"h":10,"cx":0,"cy":0,"s":1,
            "vpc":{"Walls":{"hidden":true},"Walls-Ext":{"color":1},"Other":{"lw":0.5}}})))?;
        d.add(e(json!({"type":"hatch","loops":[[0,0,1,0,1,1]],"layer":"L1","xd":{"CADCRAFT_CLASS":[[1000,"Fills"],[1070,31]]}})))?;
        d.add_in(g(cl("Walls-Ext", None)), sheet)?;
        d.define_block(&cc_cad::doc::Block::new("B1", cc_geom::P2::new(0.0, 0.0), vec![g(cl("Walls-Ext-Brick", None)), g(json!({}))]))?;
        let mut m = serde_json::Map::new();
        m.insert("classes".into(), json!([{"name":"Fills","fill":"#FF0000","color":2,"lt":"Hidden","lw":0.35,"textStyle":"T1"}]));
        d.set_meta(&m)
    })
    .unwrap();
    d
}
fn code(r: Result<impl std::fmt::Debug, ClassError>) -> Value {
    match r {
        Ok(_) => Value::Null,
        Err(ClassError::Class { code, .. }) => json!(code),
        Err(x) => panic!("{x:?}"),
    }
}
fn sum(en: &Entity) -> Value {
    json!({"id": en.id, "cls": class_of(en), "by": by_class_of(en), "vpc": en.extra.get("vpc").cloned().unwrap_or(Value::Null),
        "hasXd": en.extra.get("xd").is_some()})
}
fn log_of<'a>(o: &'a Value, label: &str) -> &'a Value {
    o["log"].as_array().unwrap().iter().find(|l| l["label"] == label).unwrap()
}

#[test]
fn document_edits_resolve_and_view() {
    let o = oracle();
    let mut d = build();
    let ok = |label: &str| log_of(&o, label)["ok"].clone();
    let err = |label: &str| log_of(&o, label).get("err").cloned().unwrap_or(Value::Null);

    // ensureUsed, then the table
    same(&recs(&ensure_used(&d)), &ok("ensureUsed"), "ensureUsed");
    let used = recs(&ensure_used(&d));
    let mut m = serde_json::Map::new();
    m.insert("classes".into(), used);
    d.change("t", |d| d.set_meta(&m)).unwrap();
    same(&recs(&class_list(&d)), &ok("classList"), "classList");
    let uses = Value::Array(class_uses(&d).into_iter().map(|(k, n)| json!([k, n])).collect());
    same(&uses, &ok("uses"), "uses");

    assert_eq!(code(add_class(&mut d, &json!({"name":"Walls-Ext","color":"#00FF00","auto":true}), "Class")), err("add Walls-Ext"));
    assert_eq!(code(add_class(&mut d, &json!("walls-ext"), "Class")), err("add dup"));
    assert_eq!(code(add_class(&mut d, &json!("none"), "Class")), err("add None"));
    assert_eq!(code(add_class(&mut d, &json!(" - "), "Class")), err("add bad"));
    let c = add_class(&mut d, &json!({"name":"Text-Notes","textStyle":"Bold","lt":"DASHED","lw":0.7}), "Class").unwrap();
    same(&c.to_value(), &ok("add Text"), "add Text");
    let c = update_class(&mut d, "walls", &json!({"color":4,"lw":0.35,"visible":true}), "Class").unwrap();
    same(&c.to_value(), &ok("update Walls"), "update Walls");
    assert_eq!(code(update_class(&mut d, "zzz", &json!({}), "Class")), err("update missing"));
    same(&update_class(&mut d, "None", &json!({"color":9}), "Class").unwrap().to_value(), &ok("update None"), "update None");
    same(&set_visible(&mut d, "Walls", false, "Class").unwrap().to_value(), &ok("visible Walls false"), "vis");

    let ov1 = json!({"Fills":{"hidden":true}});
    let ov2 = json!({"walls-ext":{"hidden":1}});
    let vis: Vec<Value> = ["Walls", "Walls-Ext", "Walls-Ext-Brick", "Fills", "zzz", "None"]
        .iter()
        .map(|n| json!([n, is_visible(&d, n, None), is_visible(&d, n, Some(&ov1)), is_visible(&d, n, Some(&ov2))]))
        .collect();
    assert_eq!(Value::Array(vis), ok("isVisible"));
    let model: Vec<Entity> = d.space_entities(MODEL).cloned().collect();
    let shown: Vec<Value> = (0..3).map(|i| json!(shown_by_class(&d, &model[i]))).collect();
    assert_eq!(Value::Array(shown), ok("shown"));
    set_visible(&mut d, "Walls", true, "Class").unwrap();

    // resolveStyle and classView over the model and the sheet's object
    let sheet = d.layouts[0].space;
    let mut ents2: Vec<Entity> = d.space_entities(MODEL).cloned().collect();
    ents2.extend(d.space_entities(sheet).cloned());
    let ovs = [
        Value::Null,
        json!({"Fills":{"color":6,"lw":0.9,"fill":"#0000FF"}}),
        json!({"walls-int":{"color":1,"lw":0.1},"Walls":{"hidden":true}}),
        json!({}),
    ];
    let mut k = 0;
    for ov in &ovs {
        let ovr = if ov.is_null() { None } else { Some(ov) };
        for en in &ents2 {
            let want = &o["resolve"][k];
            k += 1;
            let r = resolve_style(en, &d, ovr, None);
            let got = json!({"cls": r.cls, "visible": r.visible, "color": r.color, "lt": r.lt, "lw": r.lw,
                "fill": r.fill, "textStyle": r.text_style,
                "src": {"color": r.src.color, "lt": r.src.lt, "lw": r.src.lw, "fill": r.src.fill, "textStyle": r.src.text_style}});
            let w = &want["r"];
            // JS leaves fill / textStyle unset-null; src.fill / src.textStyle absent: compare the keys the reference has
            for key in ["cls", "visible", "color", "lt", "lw", "fill", "textStyle"] {
                same(&got[key], &w[key], &format!("resolve #{} {key}", k - 1));
            }
            for key in ["color", "lt", "lw"] {
                assert_eq!(got["src"][key], w["src"][key], "resolve #{} src.{key}", k - 1);
            }
            for key in ["fill", "textStyle"] {
                assert_eq!(got["src"][key], w["src"].get(key).cloned().unwrap_or(Value::Null), "resolve #{} src.{key}", k - 1);
            }
        }
    }
    let r = resolve_style(&e(json!({"type":"text","layer":"0","style":"Fancy","x":0,"y":0,"h":1,"text":"t"})), &d, None, Some("L1"));
    assert_eq!(json!(r.color), o["resolve"][k]["r"]["color"]);
    assert_eq!(json!(r.text_style), o["resolve"][k]["r"]["textStyle"]);
    let r =
        resolve_style(&e(json!({"type":"line","x1":0,"y1":0,"x2":1,"y2":1,"layer":"0","color":0,"lt":"ByBlock","lw":-2})), &d, None, None);
    same(
        &json!([r.color, r.lt, r.lw]),
        &json!([o["resolve"][k + 1]["r"]["color"], o["resolve"][k + 1]["r"]["lt"], o["resolve"][k + 1]["r"]["lw"]]),
        "byblock",
    );
    let r = resolve_style(
        &e(json!({"type":"line","x1":0,"y1":0,"x2":1,"y2":1,"layer":"nope","color":256,"lt":"bylayer","lw":-1})),
        &d,
        None,
        None,
    );
    same(
        &json!([r.color, r.lt, r.lw]),
        &json!([o["resolve"][k + 2]["r"]["color"], o["resolve"][k + 2]["r"]["lt"], o["resolve"][k + 2]["r"]["lw"]]),
        "bylayer",
    );

    for (i, ov) in ovs.iter().enumerate() {
        let want = &o["view"][i];
        let v = class_view(&d, if ov.is_null() { None } else { Some(ov) });
        assert_eq!(v.is_some(), want["has"], "classView has #{i}");
        let Some(v) = v else { continue };
        for (j, en) in ents2.iter().enumerate() {
            let got = match v.apply(en) {
                ViewOut::Hidden => json!("hidden"),
                ViewOut::Same => json!("same"),
                ViewOut::Changed(c) => {
                    let x = c.to_value();
                    json!({"color": x.get("color").cloned().unwrap_or(Value::Null), "lt": x.get("lt").cloned().unwrap_or(Value::Null),
                        "lw": x.get("lw").cloned().unwrap_or(Value::Null), "style": x.get("style").cloned().unwrap_or(Value::Null)})
                }
            };
            same(&got, &want["res"][j], &format!("classView #{i} obj {j}"));
        }
    }
    assert!(class_view(&Doc::new(), None).is_none());
    assert_eq!(o["viewEmpty"], json!(true));

    // edits
    let n = |r: Result<usize, ClassError>| r.map(|x| json!(x));
    assert_eq!(n(set_class_of(&mut d, &[1, 3, 4, 99], "Walls-Ext", None, MODEL, "Set class")).unwrap(), ok("setClassOf"));
    assert_eq!(n(set_class_of(&mut d, &[1], "new-Thing", Some(5), MODEL, "Set class")).unwrap(), ok("setClassOf new"));
    assert_eq!(n(set_class_of(&mut d, &[2], "none", Some(0), MODEL, "Set class")).unwrap(), ok("setClassOf none"));
    assert_eq!(code(set_class_of(&mut d, &[1], "", None, MODEL, "Set class")), err("setClassOf bad"));
    assert_eq!(n(set_class_of(&mut d, &[6], "Fills", None, sheet, "Set class")).unwrap(), ok("setClassOf sheet"));
    assert_eq!(n(rename_class(&mut d, "Walls", "Wall-X", "Rename class")).unwrap(), ok("rename"));
    assert_eq!(code(rename_class(&mut d, "Fills", "wall-x", "r")), err("rename exists"));
    assert_eq!(code(rename_class(&mut d, "Wall-X", "Wall-X-Y", "r")), err("rename under"));
    assert_eq!(code(rename_class(&mut d, "None", "q", "r")), err("rename None"));
    assert_eq!(n(rename_class(&mut d, "Wall-X", "WALL-X", "r")).unwrap(), ok("rename case"));
    assert_eq!(n(rename_class(&mut d, "WALL-X", "WALL-X", "r")).unwrap(), ok("rename same"));
    assert_eq!(code(rename_class(&mut d, "WALL-X", " - ", "r")), err("rename bad"));
    assert_eq!(code(delete_class(&mut d, "None", None, "d")), err("delete none"));
    assert_eq!(code(delete_class(&mut d, "qq", None, "d")), err("delete missing"));
    assert_eq!(code(delete_class(&mut d, "new", Some("nope"), "d")), err("delete to missing"));
    assert_eq!(n(delete_class(&mut d, "WALL-X", Some("Fills"), "d")).unwrap(), ok("delete"));
    assert_eq!(n(delete_class(&mut d, "Fills", None, "d")).unwrap(), ok("delete2"));
    let uses = Value::Array(class_uses(&d).into_iter().map(|(k, n)| json!([k, n])).collect());
    same(&uses, &ok("uses2"), "uses2");

    let snap = &log_of(&o, "final")["snap"];
    same(&d.meta["classes"], &snap["meta"]["classes"], "final table");
    let model: Vec<Value> = d.space_entities(MODEL).map(sum).collect();
    // the viewport has no id key in the reference's summary only when absent: ids are the same here (1..5)
    same(&Value::Array(model), &snap["model"], "final model");
    let sheet_objs: Vec<Value> = d.space_entities(sheet).map(sum).collect();
    same(&Value::Array(sheet_objs), &snap["sheet"], "final sheet");
    let blocks: Vec<Value> = d
        .blocks
        .values()
        .map(|b| {
            Value::Array(
                b.entities
                    .iter()
                    .map(|x| {
                        let mut s = sum(x);
                        s["id"] = Value::Null;
                        s
                    })
                    .collect(),
            )
        })
        .collect();
    let mut want_blocks = snap["blocks"].clone();
    for b in want_blocks.as_array_mut().unwrap() {
        for x in b.as_array_mut().unwrap() {
            x["id"] = Value::Null;
        }
    }
    same(&Value::Array(blocks), &want_blocks, "final blocks");
}

#[test]
fn hostile_input_does_not_panic() {
    let mut d = Doc::new();
    let mut m = serde_json::Map::new();
    m.insert("classes".into(), json!([5, null, "x", {"name": {"a":1}}, {"name": "A", "color": [1], "lw": 1e300}, {"name": "a"}]));
    d.change("t", |d| d.set_meta(&m)).unwrap();
    let l = class_list(&d);
    assert_eq!(l.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), vec!["None", "A"]);
    let weird = e(json!({"type":"line","x1":0,"y1":0,"x2":1,"y2":1,"xd":{"CADCRAFT_CLASS":[5, null, [], [1000], [1000, {"a":1}], "x"]}}));
    // reference (node): the first item with code 1000 that is an array wins; [1000] alone names "undefined"
    assert_eq!(class_of(&weird), "undefined");
    let _ = by_class_of(&weird);
    assert!(clean_name("\u{0}").is_none());
}
