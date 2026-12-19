//! `cadcount.js` against the JS module run under node on the same drawing models (tests/data/cadcount_*.json):
//! indexDrawing (references, layers, spaces, skipped/unplaced/unknown, xrefs, overrides), countBlocks/countShapes/
//! countTexts, catalog, hiddenLayers, nearestRef, walkInside, shapePoint, readText, drawingUnits and the hostile caps.

use cc_takeoff::cadcount::*;
use cc_takeoff::jv;
use serde_json::{Value, json};

fn cases() -> Value {
    serde_json::from_str(include_str!("data/cadcount_cases.json")).unwrap_or(Value::Null)
}
fn exp() -> Value {
    serde_json::from_str(include_str!("data/cadcount_expected.json")).unwrap_or(Value::Null)
}
fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}
fn at<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap_or(&Value::Null)
}
fn array(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
fn model() -> Value {
    at(&cases(), "model").clone()
}

#[test]
fn the_index_and_counts_match_the_js_oracle() {
    let c = cases();
    let e = exp();
    let m = model();
    let ix = index_drawing(&m, None);
    let all = ix.all().to_vec();
    assert!(same(&ix.summary(), at(&e, "summary")), "the index differs: {}", jv::stringify(&ix.summary()));
    assert_eq!(all.len(), 72);
    assert!(same(at(&ix.summary(), "skipped"), &json!({ "missing block MISSING": 1, "nested too deep": 1 })));
    assert_eq!(ix.summary().get("unplaced").and_then(Value::as_f64), Some(2.0));
    assert!(same(at(&ix.summary(), "unplacedBy"), &json!({ "AcDbProxyThing": 1, "WIPEOUT": 1 })));
    assert!(same(at(&ix.summary(), "unknown"), &json!({ "AcDbProxyThing": 2 })));
    assert!(same(at(&ix.summary(), "spaces"), &json!([{ "key": "model", "name": "Model" }, { "key": "layout:L1", "name": "K-101" }])));
    assert!(same(at(&ix.summary(), "xrefs"), &json!([{ "name": "base", "loaded": false }])));

    let bq = array(at(&c, "block_queries"));
    let be = array(at(&e, "countBlocks"));
    for (q, want) in bq.iter().zip(be.iter()) {
        let got = count_blocks(&ix, &all, q);
        assert!(same(&got, want), "countBlocks {} differs:\n got {}\nwant {}", jv::stringify(q), jv::stringify(&got), jv::stringify(want));
    }
    assert_eq!(count_blocks(&ix, &all, &bq[0]).get("total").and_then(Value::as_f64), Some(3.0), "3 shelves, the frozen one left out");
    assert_eq!(count_blocks(&ix, &all, &bq[0]).get("hiddenSkipped").and_then(Value::as_f64), Some(1.0));
    assert_eq!(
        count_blocks(&ix, &all, &bq[15]).get("byVariant").and_then(Value::as_array).map(Vec::len),
        Some(3),
        "three dynamic states apart"
    );
    assert_eq!(
        count_blocks(&ix, &all, &bq[9]).get("total").and_then(Value::as_f64),
        Some(8.0),
        "4x? no: 3x2 + 1 + the layout's one = 8 POST"
    );
    assert_eq!(
        count_blocks(&ix, &all, &bq[24]).get("total").and_then(Value::as_f64),
        Some(20.0),
        "the self-inserting block stops at the depth cap"
    );

    let tq = array(at(&c, "text_queries"));
    let te = array(at(&e, "countTexts"));
    for (q, want) in tq.iter().zip(te.iter()) {
        let got = count_texts(&ix, &all, q);
        assert!(same(&got, want), "countTexts {} differs:\n got {}\nwant {}", jv::stringify(q), jv::stringify(&got), jv::stringify(want));
    }
    assert_eq!(count_texts(&ix, &all, &tq[0]).get("total").and_then(Value::as_f64), Some(6.0), "A3: 2 texts + 4 attribute values");
    assert_eq!(count_texts(&ix, &all, &tq[1]).get("total").and_then(Value::as_f64), Some(2.0));

    assert!(same(&catalog(&ix, &all), at(&e, "catalog")), "catalog differs");
    let hv = Value::Array(hidden_layers(&ix, Some(&all)));
    assert!(same(&hv, at(&e, "hiddenLayers")), "hiddenLayers differs");
    assert_eq!(hv.as_array().map(Vec::len), Some(2));
    assert_eq!(hv[0].get("name").and_then(Value::as_str), Some("K-OLD"));

    let n1 = nearest_ref(&all, 11.0, 21.0, 5.0, None);
    assert!(same(&n1, at(&e, "nearestInsert")), "nearestRef insert differs");
    assert_eq!(n1.get("name").and_then(Value::as_str), Some("SHELF-18X48"));
    let n2 = nearest_ref(&all, 49.0, 0.0, 5.0, Some(&["shape"]));
    assert!(same(&n2, at(&e, "nearestShape")), "nearestRef shape differs");
    assert_eq!(n2.get("type").and_then(Value::as_str), Some("LINE"));
    assert!(same(&nearest_ref(&all, 99999.0, 99999.0, 1.0, None), at(&e, "nearestNone")));
}

#[test]
fn shapes_inside_blocks_and_walk_inside_match_the_js_oracle() {
    let c = cases();
    let e = exp();
    let m = model();
    let mut ix = index_drawing(&m, None);
    let all = ix.all().to_vec();
    let sq = array(at(&c, "shape_queries"));
    let se = array(at(&e, "countShapes"));
    for (q, want) in sq.iter().zip(se.iter()) {
        let mut qq = q.clone();
        if qq.get("inside").and_then(Value::as_str) == Some("MODEL") {
            qq["inside"] = json!({ "model": m.clone() });
        }
        let got = count_shapes(&mut ix, &all, &qq);
        assert!(same(&got, want), "countShapes {} differs:\n got {}\nwant {}", jv::stringify(q), jv::stringify(&got), jv::stringify(want));
    }
    // the 3 circles on E-LITE plus the one inside the LIGHT block = 4
    let mut q = json!({ "layer": "E-LITE", "type": "CIRCLE", "inside": { "model": m.clone() } });
    assert_eq!(count_shapes(&mut ix, &all, &q).get("total").and_then(Value::as_f64), Some(4.0));
    // with the accept callback refusing everything, only the top-level circles count again
    let refuse = |_: &Value| false;
    let got = count_shapes_with(&mut ix, &all, &q, Some(&refuse));
    assert_eq!(got.get("total").and_then(Value::as_f64), Some(3.0), "accept filters the shapes inside blocks");
    q["hidden"] = json!("include");
    // walkInside: the visits (kind, type, layer, depth, space) match the JS
    let mut walks: Vec<Value> = Vec::new();
    let mut visitor = |kind: &str, en: &Value, ctx: &WalkCtx| {
        walks.push(json!({
            "kind": kind,
            "type": en.get("type").cloned().unwrap_or(Value::Null),
            "layer": ctx.layer.clone().map_or(Value::Null, Value::String),
            "depth": ctx.depth as f64,
            "space": ctx.space,
        }));
    };
    walk_inside(&m, &mut ix, &mut visitor, None);
    assert!(same(&Value::Array(walks), at(&e, "walks")), "walkInside differs");
}

#[test]
fn units_points_texts_and_read_text_match_the_js_oracle() {
    let c = cases();
    let e = exp();
    for (m, want) in array(at(&c, "units_models")).iter().zip(array(at(&e, "units")).iter()) {
        let got = drawing_units(m);
        assert!(same(&got, want), "drawingUnits {} differs: {} vs {}", jv::stringify(m), jv::stringify(&got), jv::stringify(want));
    }
    assert_eq!(drawing_units(&json!({ "header": { "INSUNITS": 1 } })).get("name").and_then(Value::as_str), Some("inches"));
    assert_eq!(drawing_units(&json!({})).get("feetPerUnit"), Some(&Value::Null), "no units: no scale, never zero");
    for (en, want) in array(at(&c, "sp_entities")).iter().zip(array(at(&e, "shapePoint")).iter()) {
        let got = shape_point(en);
        assert!(same(&got, want), "shapePoint {} differs: {} vs {}", jv::stringify(en), jv::stringify(&got), jv::stringify(want));
    }
    for (en, want) in array(at(&c, "rt_entities")).iter().zip(array(at(&e, "readText")).iter()) {
        let got = Value::String(read_text(en));
        assert!(same(&got, want), "readText {} differs: {} vs {}", jv::stringify(en), jv::stringify(&got), jv::stringify(want));
    }
    if let Some(rt) = array(at(&e, "readText")).first() {
        assert_eq!(rt.as_str(), Some("A3"));
    }
    let rt = array(at(&e, "readText"));
    assert_eq!(rt.get(2).and_then(Value::as_str), Some("été"));
    assert_eq!(rt.get(3).and_then(Value::as_str), Some("LINE1 Line2"), "MTEXT codes dropped, \\P a space");
    assert_eq!(rt.get(4).and_then(Value::as_str), Some("A B1/2# C"), "stacked fraction, non-breaking space");
    assert_eq!(rt.get(8).and_then(Value::as_str), Some("FOO BAR"));
}

#[test]
fn overrides_xrefs_and_hostile_models_match_the_js_oracle() {
    let c = cases();
    let e = exp();
    let m = model();
    // the layer panel overrides the file both ways
    let ov_old = json!({ "K-OLD": true });
    let o1 = index_drawing(&m, Some(&IndexOpts { xrefs: Vec::new(), limits: None, override_map: Some(&ov_old) }));
    assert!(same(&o1.summary(), at(at(&e, "overrideOld"), "summary")), "override K-OLD true differs");
    let all1 = o1.all().to_vec();
    assert!(same(&count_blocks(&o1, &all1, &json!({ "names": ["SHELF-18X48"] })), at(at(&e, "overrideOld"), "shelves")));
    assert_eq!(count_blocks(&o1, &all1, &json!({ "names": ["SHELF-18X48"] })).get("total").and_then(Value::as_f64), Some(4.0));
    let ov_eq = json!({ "K-EQPM": false });
    let o2 = index_drawing(&m, Some(&IndexOpts { xrefs: Vec::new(), limits: None, override_map: Some(&ov_eq) }));
    assert!(same(&o2.summary(), at(at(&e, "overrideEqpm"), "summary")), "override K-EQPM false differs");
    let all2 = o2.all().to_vec();
    assert!(same(&count_blocks(&o2, &all2, &json!({ "names": ["SHELF-18X48"] })), at(at(&e, "overrideEqpm"), "shelves")));
    assert_eq!(count_blocks(&o2, &all2, &json!({ "names": ["SHELF-18X48"] })).get("hiddenSkipped").and_then(Value::as_f64), Some(3.0));
    assert!(same(at(&catalog(&o2, &all2), "layers"), at(at(&e, "overrideEqpm"), "catalogLayers")));

    // linked drawings: the xref's objects count where they are inserted, its own layers are "<xref>|<layer>"
    let xb = at(&c, "xref_base");
    let ix = index_drawing(&m, Some(&IndexOpts { xrefs: vec![("base".to_string(), xb)], limits: None, override_map: None }));
    assert!(same(&ix.summary(), at(at(&e, "xref"), "summary")), "xref index differs");
    let all = ix.all().to_vec();
    assert!(same(&count_blocks(&ix, &all, &json!({ "names": ["DOOR"] })), at(at(&e, "xref"), "doors")));
    assert_eq!(
        count_blocks(&ix, &all, &json!({ "names": ["DOOR"] })).get("hiddenSkipped").and_then(Value::as_f64),
        Some(1.0),
        "the off layer of the linked drawing"
    );
    assert!(same(&count_blocks(&ix, &all, &json!({ "names": ["DOOR"], "nested": "top" })), at(at(&e, "xref"), "doorsTop")));
    assert!(same(&count_blocks(&ix, &all, &json!({ "names": ["DOOR"], "layers": ["base|A-DOOR"] })), at(at(&e, "xref"), "doorsLayer")));
    assert!(same(
        &count_blocks(&ix, &all, &json!({ "names": ["DOOR"], "layers": ["base|A-DOOR"], "hidden": "include" })),
        at(at(&e, "xref"), "doorsLayerInclude")
    ));

    // hostile models: caps, missing blocks, NaN-like nulls, unknown classes
    for (k, limit) in [("bigMINSERT", None), ("medMINSERT", Some(json!({ "refs": 1000 }))), ("odd", None), ("unknowns", None)] {
        let hm = at(at(&c, "hostile"), k);
        let limits_v = limit.clone();
        let limits_ref = limits_v.as_ref();
        let ix = index_drawing(hm, Some(&IndexOpts { xrefs: Vec::new(), limits: limits_ref, override_map: None }));
        let key = format!("hostile_{k}");
        let want = at(&e, &key);
        assert!(same(&ix.summary(), at(want, "summary")), "hostile {k} summary differs");
        let all = ix.all().to_vec();
        let text_q = json!({ "text": if k == "odd" { "ok" } else { "x" } });
        assert!(same(&count_texts(&ix, &all, &text_q), at(want, "text")), "hostile {k} text differs");
        let blocks_q = json!({ "names": if k == "bigMINSERT" { vec!["P"] } else { vec!["P", "GONE"] } });
        assert!(same(&count_blocks(&ix, &all, &blocks_q), at(want, "blocks")), "hostile {k} blocks differs");
    }
    let big = index_drawing(at(at(&c, "hostile"), "bigMINSERT"), None);
    assert_eq!(big.skipped.get("array too large").and_then(Value::as_f64), Some(1.0));
    let med = index_drawing(
        at(at(&c, "hostile"), "medMINSERT"),
        Some(&IndexOpts { xrefs: Vec::new(), limits: Some(&json!({ "refs": 1000 })), override_map: None }),
    );
    assert!(med.truncated, "a big array stops at the object cap and says so");
    assert_eq!(med.all().len(), 1000);
    let odd = index_drawing(at(at(&c, "hostile"), "odd"), None);
    assert!(odd.all().iter().all(|r| r.get("x").and_then(Value::as_f64).is_some_and(f64::is_finite)
        && r.get("y").and_then(Value::as_f64).is_some_and(f64::is_finite)));
    assert_eq!(odd.skipped.get("missing block GONE").and_then(Value::as_f64), Some(1.0));
    let unk = index_drawing(at(at(&c, "hostile"), "unknowns"), None);
    assert_eq!(unk.unknown.get("AcDbProxyThing").and_then(Value::as_f64), Some(2.0));
    assert_eq!(unk.unplaced, 3.0);
}
