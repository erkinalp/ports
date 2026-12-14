//! The carbon factor table (`carbon-factors.js`, 0.8 EG.14) against the JS module's own answers (run under node on the
//! same rows): the starter table, clean_row's codes, merge_table, the CSV/JSON round trips, the class filter and the
//! keyword matching, norm and guard.

use cc_takeoff::carbon_factors::*;
use cc_takeoff::jv;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}
fn clean_errors(raw: Value) -> Vec<&'static str> {
    clean_row(&raw).1
}

#[test]
fn rows_and_codes() {
    let s = starter();
    assert_eq!(s.len(), 19);
    assert!(same(
        &s[0],
        &json!({ "id": "concrete", "match": ["concrete", "cement"], "classes": [], "basis": "kg", "density": 2400,
        "a1a3": 0.12, "a4": null, "a5": null, "source": "starter", "checked": false,
        "note": "Ordinary structural concrete; mixes with cement replacement are lower.", "origin": "starter" })
    ));
    assert_eq!(
        clean_errors(json!({ "id": "My Row", "match": ["Cement", "  Reinforced   Concrete"], "classes": ["IfcWall", "ifc-slab"],
            "basis": "KG", "density": "2400", "a1a3": "0.2", "a4": "", "a5": null, "source": "EPD", "checked": "yes", "note": "  a   note " })),
        vec!["bad-id", "classes"]
    );
    assert_eq!(clean_errors(json!({ "id": "x", "match": ["a"], "basis": "kg", "density": 0, "a1a3": 0.1 })), vec!["density"]);
    assert_eq!(
        clean_errors(json!({ "id": "ok", "match": ["a"], "basis": "m2", "density": "abc", "a1a3": 1e7, "a4": null, "a5": "NaN" })),
        vec!["a5", "a1a3-range"]
    );
    assert_eq!(clean_errors(json!({ "id": "ok", "match": [], "basis": "m3", "density": 5, "a1a3": 0.5 })), vec!["match"]);
    assert_eq!(clean_errors(Value::Null), vec!["row"]);
    assert_eq!(
        clean_errors(json!({ "id": "ok", "match": ["a"], "basis": "m", "density": 5, "a1a3": 0.5, "classes": ["BAD"], "a4": -2e4 })),
        vec!["classes", "a4-range"]
    );
    let (row, errs) = clean_row(&json!({ "id": "my.row-1", "match": ["Cement", "  Reinforced   Concrete"], "classes": ["IfcWall"],
        "basis": "KG", "density": "2400", "a1a3": "0.2", "a4": "", "a5": null, "source": "EPD", "checked": "yes", "note": "  a   note " }));
    assert!(errs.is_empty());
    assert!(same(
        &row.unwrap_or(Value::Null),
        &json!({ "id": "my.row-1", "match": ["cement", "reinforced concrete"], "classes": ["IFCWALL"], "basis": "kg", "density": 2400,
            "a1a3": 0.2, "a4": null, "a5": null, "source": "EPD", "checked": true, "note": "a note" })
    ));
}

#[test]
fn merge_and_files() {
    let merged =
        merge_table(&[json!({ "id": "concrete", "match": ["concrete"], "basis": "kg", "density": 2400, "a1a3": 0.1, "note": "mine" })]);
    assert_eq!(merged.len(), 19);
    let c = merged.iter().find(|r| r["id"] == json!("concrete")).cloned().unwrap_or(Value::Null);
    assert!(same(
        &c,
        &json!({ "id": "concrete", "match": ["concrete"], "classes": [], "basis": "kg", "density": 2400, "a1a3": 0.1, "a4": null,
            "a5": null, "source": "yours", "checked": false, "note": "mine", "origin": "edited" })
    ));
    let scr = merged.iter().find(|r| r["id"] == json!("screed")).cloned().unwrap_or(Value::Null);
    assert_eq!(scr["origin"], json!("starter"));
    let csv = table_csv(&starter());
    let lines: Vec<&str> = csv.split("\r\n").collect();
    assert_eq!(lines[0], "id,match,classes,basis,density,a1a3,a4,a5,source,checked,note");
    assert_eq!(
        lines[1],
        "concrete,concrete|cement,,kg,2400,0.12,,,starter,false,Ordinary structural concrete; mixes with cement replacement are lower."
    );
    let (rows, errors) = read_table_csv(&csv);
    assert!(rows.len() == 19 && errors.is_empty());
    let (rows2, errors2) = read_table_csv("a,b\n1,2");
    assert!(rows2.is_empty() && same(&Value::Array(errors2), &json!([{ "line": 1, "code": "header" }])));
    let (jr, je) = read_table_json(&table_json(&starter()));
    assert!(jr.len() == 19 && je.is_empty());
    let (_, e1) = read_table_json("nope");
    assert_eq!(e1[0]["code"], json!("json"));
    let (_, e2) = read_table_json("\u{feff}{\"format\":\"x\",\"version\":1,\"rows\":[]}");
    assert_eq!(e2[0]["code"], json!("format"));
    let (r3, e3) = read_table_json(
        &json!([{ "id": "ok", "match": ["a"], "basis": "m", "density": 5, "a1a3": 0.5 },
        { "id": "ok", "match": ["a"], "basis": "m", "density": 5, "a1a3": 0.5 }])
        .to_string(),
    );
    assert!(r3.len() == 1 && e3[0]["index"] == json!(1) && e3[0]["code"] == json!("duplicate"));
    let back = read_table_csv(&table_csv(&merged));
    assert!(back.0.len() == 19 && back.1.is_empty());
}

#[test]
fn matching_and_words() {
    let s = starter();
    let id = |v: Option<Value>| v.and_then(|x| x.get("id").and_then(Value::as_str).map(str::to_string));
    assert_eq!(id(match_row(&s, "reinforced concrete", "", "")), Some("concrete".to_string()));
    assert_eq!(id(match_row(&s, "", "Timber stud wall", "")), Some("timber".to_string()));
    assert!(match_row(&s, "paint", "concrete wall", "").is_none());
    assert_eq!(id(match_row(&s, "Concrete", "x", "IfcWall")), Some("concrete".to_string()));
    let row = json!({ "id": "x", "match": ["wall"], "classes": ["IFCWALLSTANDARDCASE"], "basis": "m2", "density": null, "a1a3": 1.0,
        "a4": null, "a5": null, "source": "s", "checked": false, "note": "" });
    assert_eq!(
        id(match_row(
            &[json!({ "id": "y", "match": ["wall"], "classes": ["IFCWALL"], "basis": "m2", "density": null, "a1a3": 1.0,
        "a4": null, "a5": null, "source": "s", "checked": false, "note": "" })],
            "wall",
            "",
            "IFCWALLSTANDARDCASE"
        )),
        Some("y".to_string())
    );
    assert!(match_row(&[row], "wall", "", "IFCSLAB").is_none());
    assert_eq!(norm("  Café  12mm "), "cafe 12mm");
    assert_eq!(guard("=1+2"), "'=1+2");
    assert_eq!(guard("-5"), "'-5");
    assert_eq!(guard("ok"), "ok");
    assert_eq!(unguard("'=1"), "=1");
    assert_eq!(norm(&jv::to_string(Some(&json!("Cement")))), "cement");
}
