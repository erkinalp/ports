//! templates.js's binding check and named values by station (0.11 SU.1941, test-civilcraft-roads11.mjs): the draft's
//! binding report (missing / kind / unused / dupkey / badkey), the example lanes template bound cleanly, the named
//! value ramp / hold / point rules, the cleaned untrusted table and `namedAt`.

use cc_civil::templates::{binding_check, clean_named, example_templates, named_at, named_value_at};
use serde_json::{Value, json};

#[test]
fn the_binding_check_reads_the_draft_not_the_cleaned_template() {
    let draft = json!({
        "name": "x",
        "params": [{ "key": "w", "value": 12, "kind": "len" }, { "key": "sl", "value": -0.02, "kind": "slope" },
                   { "key": "idle", "value": 1, "kind": "len" }, { "key": "w", "value": 9 }, { "key": "Bad Key", "value": 1 }],
        "points": [{ "code": "A", "from": "0", "kind": "slope", "dx": "w", "slope": "sl", "top": true },
                   { "code": "B", "from": "A", "kind": "delta", "dx": "widht", "dz": "sl" },
                   { "code": "C", "from": "B", "kind": "daylight", "cut": 2, "fill": "w" }]
    });
    let b = binding_check(Some(&draft));
    let uses: Vec<String> = b["bound"][0]["uses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| format!("{}{}", u["code"].as_str().unwrap(), u["field"].as_str().unwrap()))
        .collect();
    assert_eq!(uses, vec!["Adx".to_string(), "Cfill".to_string()], "w is bound to A.dx and C.fill");
    assert_eq!(b["bound"][0]["value"], json!(12));
    assert_eq!(b["bound"][1]["key"], json!("sl"), "the params keep their order");
    assert_eq!(b["bound"][1]["uses"][1]["field"], json!("dz"));
    let codes: Vec<String> = b["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| format!("{}:{}", p["code"].as_str().unwrap(), p.get("at").and_then(Value::as_str).unwrap_or("")))
        .collect();
    assert_eq!(
        codes,
        vec![
            "dupkey:w".to_string(),
            "badkey:Bad Key".to_string(),
            "missing:B".to_string(),
            "kind:B".to_string(),
            "kind:C".to_string(),
            "unused:idle".to_string()
        ]
    );
    let missing = b["problems"].as_array().unwrap().iter().find(|p| p["code"] == json!("missing")).expect("missing");
    assert_eq!(missing["vars"]["key"], json!("widht"), "the typo widht is a missing value");
    let kind_b = b["problems"].as_array().unwrap().iter().find(|p| p["code"] == json!("kind") && p["at"] == json!("B")).expect("kind B");
    assert_eq!(kind_b["vars"], json!({ "field": "dz", "key": "sl", "kind": "slope", "want": "len" }));
    let kind_c = b["problems"].as_array().unwrap().iter().find(|p| p["code"] == json!("kind") && p["at"] == json!("C")).expect("kind C");
    assert_eq!(kind_c["vars"], json!({ "field": "fill", "key": "w", "kind": "len", "want": "ratio" }));
    // the example lanes template is bound cleanly
    let ex = example_templates("ft");
    let lanes = ex.iter().find(|t| t["id"] == json!("ex-lanes")).expect("ex-lanes");
    assert!(binding_check(Some(lanes))["problems"].as_array().unwrap().is_empty(), "no problems: {}", binding_check(Some(lanes)));
    assert!(binding_check(None)["problems"].as_array().unwrap().is_empty(), "no draft, nothing to bind");
}

#[test]
fn named_values_ramp_hold_and_clean() {
    let n = json!({ "key": "w", "rows": [
        { "sta0": 100, "sta1": 200, "v0": 12, "v1": 16 },
        { "sta0": 300, "sta1": 300, "v0": 16, "v1": 10 },
        { "sta0": 400, "sta1": 500, "v0": 10, "v1": 10 }
    ] });
    let at = |sta: f64| named_value_at(Some(&n), sta).expect("a value");
    assert!((at(50.0) - 12.0).abs() < 1e-12, "before the first row: its start value");
    assert!((at(150.0) - 14.0).abs() < 1e-12, "half-way up a ramp: 14");
    assert!((at(200.0) - 16.0).abs() < 1e-12, "at the stop: 16");
    assert!((at(250.0) - 16.0).abs() < 1e-12, "between rows: the last stop value held");
    assert!((at(300.0) - 10.0).abs() < 1e-12, "a row whose start and stop stations are the same steps to its stop value");
    assert!((at(450.0) - 10.0).abs() < 1e-12, "a flat row");
    assert!((at(900.0) - 10.0).abs() < 1e-12, "after the last row: its stop value");
    assert!(named_value_at(Some(&json!({ "key": "w", "rows": [] })), 0.0).is_none(), "no rows → no value");
    assert!(named_value_at(None, 0.0).is_none());
    // the untrusted table: rows cleaned, sorted, a stop before its start becomes a point
    let c = clean_named(Some(&json!([
        { "key": "w", "rows": [{ "sta0": 5, "sta1": 1, "v0": 3, "v1": 4 }, { "sta0": "x", "v0": 1 }, { "sta0": 0, "v0": 1, "sta1": 10, "v1": 2 }] },
        { "key": "w", "rows": [] },
        { "key": "Bad Key", "rows": [{ "sta0": 0, "v0": 0 }] },
        { "key": "sl", "rows": [] }
    ])))
    .expect("one named value");
    let arr = c.as_array().unwrap();
    assert_eq!(arr.len(), 1, "the duplicate key and the bad key go; the empty rows go");
    assert_eq!(arr[0]["key"], json!("w"));
    let rows = arr[0]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "the string station row is dropped");
    assert_eq!(rows[0]["sta0"].as_f64(), Some(0.0));
    assert_eq!(rows[0]["sta1"].as_f64(), Some(10.0));
    assert_eq!(rows[1]["sta0"].as_f64(), Some(5.0));
    assert_eq!(rows[1]["sta1"].as_f64(), Some(5.0), "a stop before its start becomes a point");
    assert_eq!(rows[1]["v1"].as_f64(), Some(4.0), "its value stays as given");
    assert!(clean_named(Some(&json!([]))).is_none(), "none → null");
    assert!(clean_named(None).is_none());
    // namedAt: every named value at a station, an empty table skipped
    let named = vec![json!({ "key": "w", "rows": [{ "sta0": 100, "sta1": 200, "v0": 12, "v1": 16 }] }), json!({ "key": "sl", "rows": [] })];
    assert_eq!(named_at(&named, 150.0), json!({ "w": 14.0 }));
    assert_eq!(named_at(&named, 50.0), json!({ "w": 12.0 }));
}
