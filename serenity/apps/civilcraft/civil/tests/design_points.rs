//! design-points.js (0.12 CV.7): the design range, the next number (inside the range, the free hole, the survey
//! fallback), the point check, placing design points and marking points design / survey.

use cc_civil::design_points::{
    add_design_point, check_design_point, clean_range, design_blk, design_points, is_design, next_number, number_of, set_source, source_of,
};
use cc_civil::i18n::{self, F};
use cc_civil::js::J;
use cc_civil::points::Pt;
use cc_civil::project::{Project, js_stringify};
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

#[test]
fn the_design_range_numbers_and_point_check() {
    // designBlk / isDesign / sourceOf
    assert_eq!(design_blk(), json!({ "src": "design" }));
    assert!(is_design(Some(&json!({ "blk": { "src": "design" } }))));
    assert!(!is_design(Some(&json!({ "blk": { "src": "other" } }))));
    assert!(!is_design(Some(&json!({ "blk": null }))));
    assert!(!is_design(Some(&json!(null))));
    assert!(!is_design(None));
    assert_eq!(source_of(Some(&json!({ "blk": { "src": "design" } }))), "design");
    assert_eq!(source_of(Some(&json!({}))), "survey");
    // numberOf: the JS decimal literal after trimming and dropping commas
    assert_eq!(number_of(Some(&json!(12))), 12.0);
    assert_eq!(number_of(Some(&json!("1,234.5"))), 1234.5);
    assert_eq!(number_of(Some(&json!(" .5e1 "))), 5.0);
    assert!(number_of(Some(&json!("x"))).is_nan());
    assert!(number_of(Some(&json!(""))).is_nan());
    assert!(number_of(Some(&json!(null))).is_nan());
    assert!(number_of(None).is_nan());
    // cleanRange
    same(&clean_range(Some(&json!({ "from": 1, "to": 100 }))), &json!({ "from": 1, "to": 100 }), "a range");
    same(&clean_range(Some(&json!({ "from": "10", "to": "" }))), &json!({ "from": 10, "to": null }), "an open range");
    same(&clean_range(Some(&json!({ "from": 1.9, "to": 5.7 }))), &json!({ "from": 1, "to": 5 }), "floored");
    assert_eq!(clean_range(Some(&json!({ "from": 0, "to": 5 }))), Value::Null, "from must be >= 1");
    assert_eq!(clean_range(Some(&json!({ "from": 5, "to": 4 }))), Value::Null, "to below from");
    same(&clean_range(Some(&json!({ "from": "1,000", "to": null }))), &json!({ "from": 1000, "to": null }), "commas");
    assert_eq!(clean_range(Some(&json!({ "from": 1, "to": 1e12 }))), Value::Null, "to must be < 1e12");
    assert_eq!(clean_range(None), Value::Null);
    assert_eq!(clean_range(Some(&json!({ "from": "x" }))), Value::Null);
    assert_eq!(clean_range(Some(&json!({ "to": 5 }))), Value::Null, "no from");
    // nextNumber
    let pts: Vec<Value> = ["1", "2", "5", "12"].iter().map(|n| json!({ "n": n })).collect();
    let nx = |points: &[Value], r: Value| next_number(points, if r.is_null() { None } else { Some(&r) });
    same(&nx(&pts, Value::Null), &json!({ "n": "13", "inRange": true }), "no range: the highest + 1");
    same(&nx(&pts, json!({ "from": 10, "to": 20 })), &json!({ "n": "13", "inRange": true }), "after 12 inside the range");
    same(&nx(&pts, json!({ "from": 12, "to": 20 })), &json!({ "n": "13", "inRange": true }), "12 is the range start and used");
    same(&nx(&pts, json!({ "from": 13, "to": 14 })), &json!({ "n": "13", "inRange": true }), "an unused range starts at its from");
    same(&nx(&pts, json!({ "from": 10, "to": null })), &json!({ "n": "13", "inRange": true }), "an open range");
    same(&nx(&pts, json!({ "from": 1, "to": 2 })), &json!({ "n": "13", "inRange": false }), "a full range: the survey rule outside it");
    same(&nx(&pts, json!({ "from": 20, "to": 22 })), &json!({ "n": "20", "inRange": true }), "an untouched range");
    same(
        &nx(&[json!({ "n": "10" }), json!({ "n": "11" }), json!({ "n": "7" })], json!({ "from": 10, "to": 11 })),
        &json!({ "n": "8", "inRange": false }),
        "full range: outside it 7 is the highest → 8",
    );
    same(&nx(&[], json!({ "from": 5, "to": 6 })), &json!({ "n": "5", "inRange": true }), "an empty table");
    same(&nx(&[], Value::Null), &json!({ "n": "1", "inRange": true }), "an empty table, no range");
    // checkDesignPoint
    let t: Vec<Value> = ["1", "2", "5", "12"].iter().map(|n| json!({ "n": n })).collect();
    let t1 = check_design_point(&t, Some(&json!({ "x": 10, "y": 20, "z": 100, "d": "DSG TOP", "n": "" })), None);
    same(
        &t1,
        &json!({ "ok": true, "point": { "n": "13", "x": 10, "y": 20, "z": 100, "d": "DSG TOP", "blk": { "src": "design" } }, "errors": {}, "message": "" }),
        "a valid point takes the next number",
    );
    let t2 = check_design_point(&t, Some(&json!({ "x": "10.5", "y": "2,0", "z": "  ", "d": "x", "n": "7" })), None);
    assert_eq!(t2["ok"], json!(true));
    assert_eq!(t2["point"]["n"], json!("7"));
    assert_eq!(t2["point"]["x"].as_f64(), Some(10.5));
    assert_eq!(t2["point"]["y"].as_f64(), Some(20.0));
    assert_eq!(t2["point"]["z"], Value::Null, "blank z is none");
    let t3 =
        check_design_point(&t, Some(&json!({ "x": 10, "y": 20, "z": 100, "d": "d", "n": "5" })), Some(&json!({ "from": 50, "to": 60 })));
    assert_eq!(t3["ok"], json!(false));
    assert_eq!(t3["errors"]["n"], json!(i18n::t("pt.edit.n.taken", &[("n", F::from("5"))])));
    assert_eq!(t3["message"], json!(i18n::t("pt.edit.n.taken", &[("n", F::from("5"))])));
    let t4 = check_design_point(&t, Some(&json!({ "x": 1e9, "y": 3, "z": 1e6, "d": "x".repeat(201), "n": "n".repeat(41) })), None);
    assert_eq!(t4["ok"], json!(false));
    assert_eq!(t4["errors"]["xy"], json!(i18n::t("pt.edit.coord", &[])));
    assert_eq!(t4["errors"]["z"], json!(i18n::t("pt.edit.z", &[])));
    assert_eq!(t4["errors"]["d"], json!(i18n::t("pt.edit.d.long", &[])));
    assert_eq!(t4["errors"]["n"], json!(i18n::t("pt.edit.n.long", &[])));
    assert_eq!(t4["message"], json!(i18n::t("pt.edit.coord", &[])), "the first error in the JS order");
    let t5 = check_design_point(&t, Some(&json!({ "x": "abc", "y": 2, "z": "bad", "d": "", "n": "1" })), None);
    assert_eq!(t5["ok"], json!(false));
    assert_eq!(t5["errors"]["xy"], json!(i18n::t("pt.edit.coord", &[])));
    assert_eq!(t5["errors"]["z"], json!(i18n::t("pt.edit.z", &[])));
    assert_eq!(t5["errors"]["n"], json!(i18n::t("pt.edit.n.taken", &[("n", F::from("1"))])));
    assert_eq!(t5["message"], json!(i18n::t("pt.edit.coord", &[])));
    let t6 = check_design_point(&t, Some(&json!({ "x": 1, "y": 2, "z": 0, "d": "DSG\u{0001}TOP", "n": "" })), None);
    assert_eq!(t6["ok"], json!(true));
    assert_eq!(t6["point"]["z"].as_f64(), Some(0.0));
    assert_eq!(t6["point"]["d"], json!("DSG TOP"));
    let t7 = check_design_point(&t, Some(&json!({ "x": 1, "y": 2, "z": null, "d": null, "n": null })), None);
    assert_eq!(t7["ok"], json!(true));
    assert_eq!(t7["point"]["z"], Value::Null);
    assert_eq!(t7["point"]["d"], json!(""));
    assert_eq!(t7["point"]["n"], json!("13"));
    // ---- the project side
    let mut p = Project::new();
    let mk = |n: &str, z: Option<f64>, design: bool| Pt { n: n.into(), x: 0.0, y: 0.0, z, d: "G".into(), blk: design.then(design_blk) };
    p.set_points(vec![mk("1", Some(10.0), false), mk("2", Some(11.0), true), mk("5", None, false)], "t.csv");
    p.change("range", &mut |s: &mut Value| {
        s["designRange"] = json!({ "from": 10, "to": 20 });
    });
    // the next number comes from the range
    let r = add_design_point(&mut p, Some(&json!({ "x": 10, "y": 20, "z": 100, "d": "DSG TOP" })), None);
    assert_eq!(r["ok"], json!(true));
    assert_eq!(r["point"]["n"], json!("10"));
    assert_eq!(p.points.len(), 4);
    assert_eq!(p.points[3].n, "10");
    assert_eq!(p.points[3].blk, Some(json!({ "src": "design" })));
    assert_eq!(p.points[3].d, "DSG TOP");
    // the next design point takes 11 in the range; a bad spec does not edit; undo removes the point
    let r2 = add_design_point(&mut p, Some(&json!({ "x": 1, "y": 2 })), None);
    assert_eq!(r2["point"]["n"], json!("11"));
    let bad = add_design_point(&mut p, Some(&json!({ "x": "no", "y": 2 })), None);
    assert_eq!(bad["ok"], json!(false));
    assert_eq!(p.points.len(), 5, "a refused design point adds nothing");
    assert_eq!(design_points(&p).len(), 3, "the two added plus the original design point 2");
    assert!(p.undo().is_some());
    assert_eq!(p.points.len(), 4, "undo removes the last design point");
    // setSource: make 1 and 5 design; unmake 2 (its blk carries only src, so it is dropped)
    let n1 = set_source(&mut p, Some(&json!(["1", "2", "5"])), "design", None);
    assert_eq!(n1, 2.0, "2 is already design; 1 and 5 become design");
    assert!(is_design(Some(&p.points[0].j())));
    assert!(is_design(Some(&p.points[2].j())));
    let n2 = set_source(&mut p, Some(&json!(["2"])), "survey", None);
    assert_eq!(n2, 1.0);
    assert_eq!(p.points[1].blk, None, "a plain design blk is dropped on unmake");
    // a block point keeps its blk when unmaking (name or v present)
    p.set_points(
        vec![
            Pt { n: "20".into(), x: 0.0, y: 0.0, z: None, d: "".into(), blk: Some(json!({ "name": "B", "src": "design" })) },
            Pt { n: "21".into(), x: 0.0, y: 0.0, z: None, d: "".into(), blk: Some(json!({ "v": 2, "src": "design" })) },
            Pt { n: "22".into(), x: 0.0, y: 0.0, z: None, d: "".into(), blk: Some(json!({ "foo": 1, "src": "design" })) },
            Pt { n: "23".into(), x: 0.0, y: 0.0, z: None, d: "".into(), blk: None },
        ],
        "t2.csv",
    );
    let n3 = set_source(&mut p, Some(&json!(["20", "21", "22", "23"])), "survey", Some("custom label"));
    assert_eq!(n3, 3.0, "20, 21, 22 were design; 23 was survey");
    assert_eq!(p.points[0].blk, Some(json!({ "name": "B", "src": "design" })), "a named block keeps its blk");
    assert_eq!(p.points[1].blk, Some(json!({ "v": 2, "src": "design" })), "a second reading keeps its blk");
    assert_eq!(p.points[2].blk, None, "any other blk is dropped");
    assert_eq!(p.points[3].blk, None);
    // invalid source / empty names: 0, no change
    assert_eq!(set_source(&mut p, Some(&json!(["23"])), "bad", None), 0.0);
    assert_eq!(set_source(&mut p, Some(&json!([])), "design", None), 0.0);
    let n4 = set_source(&mut p, Some(&json!(["23", "23"])), "design", None);
    assert_eq!(n4, 1.0);
    assert!(is_design(Some(&p.points[3].j())));
}
