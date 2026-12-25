//! tables_cad.rs against the JavaScript module (tables-cad.js, CadCraft 0.16.0). `tests/data/tables_cad_oracle.json` was
//! made by running the reference under node on the inputs below: `node tables_oracle.mjs > tables_cad_oracle.json` (the
//! script is kept with the worker's scratch files). tables-cad.js was loaded with `fromFileTable` of tables.js replaced by a
//! stand-in that hands back its arguments (`{ t, styles }`), because the table engine (tables.js) is not in the Rust tree: the
//! parts that stand alone are compared, the rest of the module is not ported.

use std::collections::HashSet;

use cc_cad::doc::Block;
use cc_cad::entity::Entity;
use cc_cad_geom::geom::m_apply;
use cc_cad_geom::tables_cad::*;
use cc_geom::P2;
use serde_json::{Value, json};

fn oracle() -> Value {
    serde_json::from_str(include_str!("data/tables_cad_oracle.json")).unwrap()
}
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
        // the port writes NaN as "$NaN" (entity::num); the oracle's JSON writer wrote "NaN"
        (Value::String(x), Value::String(y)) if x == "$NaN" && y == "NaN" => {}
        _ => assert_eq!(a, b, "{path}"),
    }
}
fn pieces(o: &Value) -> Vec<Vec<String>> {
    o["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect())
        .collect()
}

#[test]
fn what_is_a_table_reference() {
    let o = oracle();
    let rec = json!({"v": 1});
    let head = o["pieces"][0][0].as_str().unwrap().to_string();
    let xd = |strs: &[&str]| json!({ TABLE_APP: strs.iter().map(|s| json!([1000, s])).collect::<Vec<_>>() });
    let ins = |extra: Value| {
        let mut v = json!({"type": "insert", "block": "B", "x": 0, "y": 0});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    };
    // the same cases, in the same order, as the reference's run
    let cases: Vec<Value> = vec![
        ins(json!({"_tbl": rec})),
        ins(json!({"_tbl": null})),
        json!({"type": "line", "x1": 0, "y1": 0, "x2": 1, "y2": 1, "_tbl": rec}),
        ins(json!({"xd": xd(&[&head])})),
        ins(json!({"xd": xd(&["x", &head])})),
        ins(json!({"xd": xd(&["CCT1:H:12345:1:a"])})),
        ins(json!({"xd": xd(&["CCT1:H:1:1234567890:a"])})),
        ins(json!({"xd": xd(&["CCT1:H:1:1:ABC"])})),
        ins(json!({"xd": xd(&["CCT1:H:1:1:abcdefghi"])})),
        ins(json!({"xd": xd(&["CCT1:H:1:1:a\n"])})),
        ins(json!({"xd": xd(&["CCT1:H:1:1"])})),
        ins(json!({"xd": {TABLE_APP: [[1001, head], ["1000", head]]}})),
        ins(json!({"xd": {TABLE_APP: "x"}})),
        ins(json!({"xd": {"cadcraft_table": [[1000, head]]}})),
        Value::Null,
        json!({}),
        ins(json!({})),
        ins(json!({"xd": {TABLE_APP: [[1000]]}})),
    ];
    for (i, c) in cases.iter().enumerate() {
        let got = if c.is_object() && !c.as_object().unwrap().is_empty() { is_table(&Entity::from_value(c)) } else { false };
        assert_eq!(json!(got), o["isTable"][i], "isTable #{i}");
    }
    assert!(
        is_table_block_name("*T12")
            && is_table_block_name("*u3")
            && !is_table_block_name("*T")
            && !is_table_block_name("T1")
            && !is_table_block_name("*T1x")
            && !is_table_block_name("*V1")
    );
    let h = pack_head(&[head]).unwrap();
    assert_eq!((h.pieces, h.length), (1, 404));
    assert_eq!(strs_of(Some(&json!([[1000, "a"], [1001, "b"], ["1000", 5], [1000], "x"]))), vec!["a", "5", "undefined"]);
}

#[test]
fn the_block_that_draws_a_table() {
    let o = oracle();
    // freeBlock: *T1 and *T3 exist, then *T2 is taken
    let mut have: HashSet<String> = ["*T1", "*T3"].iter().map(|s| s.to_string()).collect();
    let n1 = free_block(&|n| have.contains(n), None);
    have.insert(n1.clone());
    let n2 = free_block(&|n| have.contains(n), None);
    assert_eq!(json!([n1, n2]), o["add"]["names"]);
    let taken: HashSet<String> = ["*T1".to_string()].into_iter().collect();
    assert_eq!(free_block(&|_| false, Some(&taken)), "*T2");

    // withPiece0: the other data stays, the reader's keys go
    let e = Entity::from_value(&json!({"type": "insert", "block": "*T1", "x": 0, "y": 0, "layer": "0", "xd": {"OTHER": [[1000, "q"]]},
        "_tbl": {}, "_tblFile": {"a": 1}, "_dwg": {"b": 2}}));
    let out = with_piece0(&e, &pieces(&o));
    let v = out.to_value();
    same(&v["xd"], &o["piece0"]["after"]["xd"], "withPiece0 xd");
    assert!(v.get("_tbl").is_none() && v.get("_tblFile").is_none() && v.get("_dwg").is_none());

    // matrixOf, through the cell corners the reference gave for two placed tables
    for (key, ins) in [("corners", &o["corners"]), ("corners2", &o["corners2"])] {
        let i = &ins["insert"];
        let en = Entity::from_value(
            &json!({"type": "insert", "block": "*T1", "x": i["x"], "y": i["y"], "rot": i["rot"], "sx": i["sx"], "sy": i["sy"]}),
        );
        let m = matrix_of(&en);
        let world: Vec<Value> = ins["local"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                let q = m_apply(&m, P2::new(p[0].as_f64().unwrap(), p[1].as_f64().unwrap()));
                json!([q.x, q.y])
            })
            .collect();
        same(&Value::Array(world), &ins["world"], key);
    }
    // an entity without insert fields has no matrix
    assert!(matrix_of(&Entity::from_value(&json!({"type": "line", "x1": 0, "y1": 0, "x2": 1, "y2": 1})))[4].is_nan());

    // tableDrawnByUs
    let line = |layer: &str| Entity::from_value(&json!({"type": "line", "layer": layer, "x1": 0, "y1": 0, "x2": 1, "y2": 1}));
    let circle = Entity::from_value(&json!({"type": "circle", "layer": "0", "cx": 0, "cy": 0, "r": 1}));
    assert!(table_drawn_by_us(&Block::new("a", P2::new(0.0, 0.0), vec![line("0")])));
    assert!(table_drawn_by_us(&Block::new("a", P2::new(0.0, 0.0), vec![])));
    assert!(!table_drawn_by_us(&Block::new("a", P2::new(0.0, 0.0), vec![line("0"), line("X")])));
    assert!(!table_drawn_by_us(&Block::new("a", P2::new(0.0, 0.0), vec![circle])));
    assert_eq!(rect_loop(1.0, 2.0, 3.0, 4.0), [1.0, 2.0, 3.0, 2.0, 3.0, 4.0, 1.0, 4.0]);
}

#[test]
fn tables_other_programs_wrote() {
    let o = oracle();
    // styleObject: the reference's table style object (its handle was added by dwgTableEntity)
    for k in ["styleObject", "styleObject2"] {
        let mut want = o[k]["object"].clone();
        want.as_object_mut().unwrap().remove("handle");
        same(&style_object(&o[k]["style"]), &want, k);
    }
    // the DWG tables: placement, the style turned into `styles`, the print of the record and the file data it keeps
    let tbl = json!({"rows": [{"height": 5}], "columns": [{"width": 10}], "cells": [[{"type": "text", "value": "x", "handle": "AB"}]], "merged": [],
        "style": "0A1", "styleName": "Nm", "handle": "ZZ", "raw": 1, "_k": 2});
    let sty = |h: Value, over: Value| {
        let mut s = json!({"type": "TABLESTYLE", "handle": h, "name": "Nm", "hMargin": 1.5,
            "cellStyles": [{"id": 3, "name": "_DATA", "textHeight": 2.5, "align": 4}, {"id": 1, "name": "_TITLE", "textHeight": 0, "align": 2}, {"name": "_header", "align": 99}]});
        for (k, v) in over.as_object().unwrap() {
            s[k] = v.clone();
        }
        s
    };
    let with = |k: &str, v: Value| {
        let mut t = tbl.clone();
        t[k] = v;
        t
    };
    let cases: Vec<(Value, Value)> = vec![
        (
            json!({"table": tbl, "insert": {"x": 1, "y": 2}, "scale": {"x": 2, "y": 3}, "rotation": 0.5}),
            json!({"objects": [sty(json!("0a1"), json!({}))]}),
        ),
        (json!({"table": tbl, "insert": {"x": 1}, "horizDir": {"x": -1, "y": 0}}), json!({"objects": [sty(json!("A1"), json!({}))]})),
        (
            json!({"table": tbl, "insert": {}, "horizDir": {"x": 0, "y": 1}, "rotation": 1e-15}),
            json!({"objects": [sty(json!("x"), json!({"cellStyles": [{"id": 3, "textHeight": 0}]}))]}),
        ),
        (
            json!({"table": with("style", json!(0)), "scale": {}, "horizDir": {"x": 1, "y": 0}, "rotation": 7}),
            json!({"objects": [sty(json!("9"), json!({})), sty(json!("0"), json!({"name": "Nm"}))]}),
        ),
        (json!({"table": with("style", json!("")), "rotation": -1}), json!({"objects": [sty(json!("QQ"), json!({"hMargin": -1}))]})),
        (json!({"table": tbl, "rotation": "x", "horizDir": {"x": "a", "y": 1}}), json!({"objects": []})),
        (json!({"table": tbl}), Value::Null),
        (json!({}), json!({"objects": []})),
        (json!({"table": tbl, "horizDir": {"x": -2}}), json!({"objects": [sty(json!("00A1"), json!({"cellStyles": "x"}))]})),
    ];
    for (i, (e, db)) in cases.iter().enumerate() {
        let want = &o["dwg"][i];
        same(&Value::Object(dwg_table_placement(e)), &want["f"], &format!("dwg placement #{i}"));
        let styles = file_styles_for_dwg_table(e, db);
        let has_rec = e.get("table").is_some();
        assert_eq!(json!(has_rec), want["hasRec"], "dwg hasRec #{i}");
        if has_rec {
            same(&styles.clone().unwrap_or(Value::Null), &want["styles"], &format!("dwg styles #{i}"));
            // sig: the print of what the reference's stand-in record was; src: the file data kept with it
            let rec = json!({"t": e["table"], "styles": styles});
            assert_eq!(json!(fnv(&serde_json::to_string(&rec).unwrap())), want["dwg"]["sig"], "dwg sig #{i}");
            let src = dwg_table_src(e, db);
            same(&src, &want["dwg"]["src"], &format!("dwg src #{i}"));
        }
    }
    assert_eq!(hk(Some(&json!("00"))), "0");
    assert_eq!(hk(Some(&json!("0a1"))), "A1");
    assert_eq!(hk(Some(&json!(0))), "0");
    assert_eq!(hk(None), "");
    assert_eq!(hk(Some(&json!(""))), "");
    assert_eq!(fnv(""), "ztntfp"); // 0x811c9dc5 in base 36 (node: (0x811c9dc5).toString(36))
    assert_eq!(num_align("BR"), Some(9));
    assert_eq!(align_num("5"), Some("MC"));
    assert_eq!(align_num("05"), None);
    assert_eq!(align_num("10"), None);
}

#[test]
fn dxf_tables() {
    let o = oracle();
    for (i, row) in o["dxf"].as_array().unwrap().iter().enumerate() {
        let g = &row["groups"];
        // a group that is not a pair makes the reference throw; there is nothing to compare
        if row["f"] == json!("threw") || row["rec"] == json!("threw") {
            assert!(file_table_from_dxf(g).is_none());
            continue;
        }
        let f = dxf_table_placement(g).map_or(Value::Null, Value::Object);
        same(&f, &row["f"], &format!("dxf placement #{i}"));
        let rec = file_table_from_dxf(g).unwrap_or(Value::Null);
        same(&rec, &row["rec"], &format!("dxf table model #{i}"));
    }
}

#[test]
fn hostile_dxf_groups_do_not_panic() {
    for g in [
        json!(null),
        json!("x"),
        json!([null, 5, "a", [], [100], [100, "AcDbTable"], [[100, "AcDbTable"]]]),
        json!([[100, "AcDbTable"], [91, 1e300], [92, 1], [171, 1]]),
        json!([[100, "AcDbTable"], [91, 2000], [92, 200], [171, 1]]),
        json!([[100, "AcDbTable"], [91, -1], [92, 1]]),
    ] {
        let _ = file_table_from_dxf(&g);
        let _ = dxf_table_placement(&g);
    }
    let _ = dwg_table_placement(&json!({"insert": 5, "scale": "x", "horizDir": []}));
    let _ = file_styles_for_dwg_table(&json!({"table": {"style": {}}}), &json!({"objects": [null, 5, {"type": "TABLESTYLE"}]}));
}
