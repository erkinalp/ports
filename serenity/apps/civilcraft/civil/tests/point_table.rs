//! point-table.js (0.11): the table's observable API (get / at / values / names / views / rows / block JSON and pretty
//! rows / edits) and the hidden point groups' `visibleTable`.

use cc_civil::i18n::F;
use cc_civil::js::J;
use cc_civil::point_groups::{add_group, update_group, visible_table};
use cc_civil::point_table::{PointTable, BLOCK, MAX_BLOCK};
use cc_civil::points::Pt;
use cc_civil::project::{js_stringify, Project};
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn pj(p: &Pt) -> Value {
    p.j()
}

fn pts() -> Vec<Pt> {
    vec![
        Pt { n: "1".into(), x: 10.0, y: 20.0, z: Some(30.0), d: "EP".into(), blk: None },
        Pt { n: "2".into(), x: 1.5, y: -2.0, z: None, d: "CURB, \"x\"".into(), blk: None },
        Pt { n: "A5".into(), x: 0.0, y: 0.0, z: Some(0.0), d: "=SUM(1)".into(), blk: Some(json!({ "src": "design" })) },
        Pt { n: "2".into(), x: 3.0, y: 4.0, z: Some(5.0), d: "DUP".into(), blk: None },
    ]
}

#[test]
fn the_point_table_views_rows_and_edits() {
    assert_eq!((BLOCK, MAX_BLOCK), (4096, 8192));
    let t = PointTable::from_points(pts());
    assert_eq!((t.count(), t.version), (4, 0));
    // get / at
    same(&pj(&t.get(0).unwrap()), &json!({ "n": "1", "x": 10, "y": 20, "z": 30, "d": "EP" }), "get(0)");
    same(&pj(&t.get(2).unwrap()), &json!({ "n": "A5", "x": 0, "y": 0, "z": 0, "d": "=SUM(1)", "blk": { "src": "design" } }), "get(2)");
    assert!(t.get(9).is_none());
    assert_eq!(t.at(-1.0).unwrap().n, "2", "at(-1): the last row");
    assert_eq!(t.at(1.9).unwrap().x, 1.5, "at truncates");
    assert_eq!(t.at(f64::NAN).unwrap().n, "1", "at(NaN) is row 0");
    // single values
    assert_eq!(t.x(1), 1.5);
    assert_eq!(t.y(1), -2.0);
    assert_eq!(t.z(1), None);
    assert_eq!(t.z(2), Some(0.0));
    assert_eq!(t.name(2).unwrap(), "A5");
    assert_eq!(t.desc(1).unwrap(), "CURB, \"x\"");
    assert_eq!(t.count_with_z(), 3);
    assert_eq!(t.names(), vec!["1", "2", "A5", "2"]);
    assert_eq!(t.name_set(), vec!["1", "2", "A5"], "distinct in first-seen order");
    assert_eq!(t.index_of_name("2"), 1, "the first row named 2");
    assert_eq!(t.index_of_name("A5"), 2);
    assert_eq!(t.index_of_name("zz"), -1);
    // where* / views
    let w = t.where_name(&|n| n == "2");
    assert_eq!(w.len(), 2);
    assert_eq!((w[0].x, w[1].x), (1.5, 3.0));
    assert_eq!(t.indexes_where_name(&|n| n == "2"), vec![1, 3]);
    // rows (the project file)
    same(
        &Value::Array(t.rows()),
        &json!([
            ["1", 10, 20, 30, "EP"],
            ["2", 1.5, -2, null, "CURB, \"x\""],
            ["A5", 0, 0, 0, "=SUM(1)", { "src": "design" }],
            ["2", 3, 4, 5, "DUP"]
        ]),
        "rows()",
    );
    // block JSON and pretty rows
    assert_eq!(t.block_count(), 1);
    assert_eq!(
        t.block_rows_json(0),
        "[[\"1\",10,20,30,\"EP\"],[\"2\",1.5,-2,null,\"CURB, \\\"x\\\"\"],[\"A5\",0,0,0,\"=SUM(1)\",{\"src\":\"design\"}],[\"2\",3,4,5,\"DUP\"]]"
    );
    let pretty = t.block_rows_pretty(0, None);
    assert_eq!(pretty.len(), 4);
    assert_eq!(pretty[0], "[\n   \"1\",\n   10,\n   20,\n   30,\n   \"EP\"\n  ]");
    assert_eq!(
        pretty[2],
        "[\n   \"A5\",\n   0,\n   0,\n   0,\n   \"=SUM(1)\",\n   {\n    \"src\": \"design\"\n   }\n  ]",
        "a blk row: JSON.stringify(row, null, 1) shifted two spaces"
    );
    // a fix is applied to the blk rows only
    let fixed = t.block_rows_pretty(2, Some(&|s| format!("FIX:{}", s.len())));
    assert!(fixed.is_empty(), "no block 2 in a 4-row table");
    // edits: append, setRow, removeAt, insertAt, truncate
    let mut t2 = PointTable::from_points(pts());
    t2.append(&[Pt { n: "9".into(), x: 9.0, y: 8.0, z: Some(7.0), d: "NEW".into(), blk: None }]);
    assert_eq!((t2.count(), t2.version), (5, 1));
    same(&pj(&t2.get(4).unwrap()), &json!({ "n": "9", "x": 9, "y": 8, "z": 7, "d": "NEW" }), "the appended row");
    t2.set_row(1, Pt { n: "2b".into(), x: 2.5, y: 3.5, z: Some(4.5), d: "CHG".into(), blk: None });
    assert_eq!((t2.version, t2.get(1).unwrap().n.clone()), (2, "2b".to_string()));
    let gone = t2.remove_at(&[0, 2, 3]);
    assert_eq!(gone.count(), 3);
    assert_eq!(gone.version, 1);
    same(
        &Value::Array(gone.rows()),
        &json!([["1", 10, 20, 30, "EP"], ["A5", 0, 0, 0, "=SUM(1)", { "src": "design" }], ["2", 3, 4, 5, "DUP"]]),
        "the removed rows, in order",
    );
    assert_eq!((t2.count(), t2.version), (2, 3));
    same(&Value::Array(t2.rows()), &json!([["2b", 2.5, 3.5, 4.5, "CHG"], ["9", 9, 8, 7, "NEW"]]), "the kept rows");
    t2.insert_at(&[0, 2], &gone);
    assert_eq!((t2.count(), t2.version), (4, 4));
    same(
        &Value::Array(t2.rows()),
        &json!([["1", 10, 20, 30, "EP"], ["2b", 2.5, 3.5, 4.5, "CHG"], ["A5", 0, 0, 0, "=SUM(1)", { "src": "design" }], ["9", 9, 8, 7, "NEW"]]),
        "the rows put back",
    );
    t2.truncate(2);
    assert_eq!((t2.count(), t2.version), (2, 5));
    same(
        &Value::Array(t2.block_rows_pretty(0, None).into_iter().map(Value::String).collect()),
        &json!(["[\n   \"1\",\n   10,\n   20,\n   30,\n   \"EP\"\n  ]", "[\n   \"2b\",\n   2.5,\n   3.5,\n   4.5,\n   \"CHG\"\n  ]"]),
        "the pretty rows after truncate",
    );
    t2.truncate(9);
    assert_eq!(t2.version, 5, "truncating past the end changes nothing");
    // setXY / getXY
    let mut t3 = PointTable::from_points(pts());
    t3.set_xy(&[100.0, 101.0, 102.0, 103.0], &[200.0, 201.0, 202.0, 203.0]);
    assert_eq!(t3.version, 1);
    let (xs, ys) = t3.get_xy();
    assert_eq!(xs, vec![100.0, 101.0, 102.0, 103.0]);
    assert_eq!(ys, vec![200.0, 201.0, 202.0, 203.0]);
    same(
        &Value::Array(t3.rows()),
        &json!([
            ["1", 100, 200, 30, "EP"],
            ["2", 101, 201, null, "CURB, \"x\""],
            ["A5", 102, 202, 0, "=SUM(1)", { "src": "design" }],
            ["2", 103, 203, 5, "DUP"]
        ]),
        "setXY keeps the rest of each row",
    );
    // blocks of BLOCK rows: a 5000-row table has two blocks
    let many: Vec<Pt> = (0..5000).map(|i| Pt { n: i.to_string(), x: i as f64, y: 0.0, z: None, d: "".into(), blk: None }).collect();
    let tm = PointTable::from_points(many);
    assert_eq!(tm.block_count(), 2);
    assert_eq!(tm.block_range(0), (0, 4096));
    assert_eq!(tm.block_range(1), (4096, 5000));
    let second: Value = serde_json::from_str(&tm.block_rows_json(1)).expect("valid JSON");
    assert_eq!(second.as_array().unwrap().len(), 904);
    assert_eq!(second[0][0], json!("4096"));
    // ---- visibleTable: hidden groups take their points out
    let mut p = Project::new();
    let mk = |n: &str, d: &str| Pt { n: n.into(), x: 0.0, y: 0.0, z: None, d: d.into(), blk: None };
    p.set_points(vec![mk("1", "EP A"), mk("2", "CURB"), mk("3", "EP B")], "t.csv");
    // no groups: every point
    assert_eq!(visible_table(&p).count(), 3);
    let g = add_group(&mut p, Some(&json!({ "name": "EPs", "rules": { "code": "EP*" } }))).expect("a group");
    let id = g["id"].as_str().unwrap();
    assert_eq!(visible_table(&p).count(), 3, "a shown group hides nothing");
    update_group(&mut p, id, Some(&json!({ "show": false })), None);
    let vis = visible_table(&p);
    assert_eq!(vis.count(), 1, "the EP points are hidden");
    assert_eq!(vis.names(), vec!["2"]);
    update_group(&mut p, id, Some(&json!({ "show": true })), None);
    assert_eq!(visible_table(&p).count(), 3);
    // a hidden group that matches nothing hides nothing
    let g2 = add_group(&mut p, Some(&json!({ "name": "none", "rules": { "code": "ZZZ*" }, "show": false }))).expect("a group");
    assert_eq!(visible_table(&p).count(), 3);
    let _ = (g2, F::from(1));
}

#[test]
fn the_freeze_token_holds_the_rows_as_they_were() {
    let mut t = PointTable::from_points(pts());
    // the autosave takes a token; row edits after it must not change what the token holds
    let token = t.freeze();
    let before_rows = token.rows();
    assert_eq!((token.count(), token.version), (4, 0));
    t.append(&[Pt { n: "9".into(), x: 9.0, y: 8.0, z: Some(7.0), d: "NEW".into(), blk: None }]);
    t.set_row(0, Pt { n: "1b".into(), x: 1.0, y: 1.0, z: None, d: "CHG".into(), blk: None });
    let _gone = t.remove_at(&[1]);
    t.truncate(2);
    assert_eq!((t.count(), t.version), (2, 4), "the table moved on");
    same(&Value::Array(token.rows()), &Value::Array(before_rows.clone()), "the token's rows are as they were at the freeze");
    assert_eq!((token.count(), token.version), (4, 0), "the token is a snapshot, not a view");
    same(
        &Value::Array(token.rows()),
        &json!([
            ["1", 10, 20, 30, "EP"],
            ["2", 1.5, -2, null, "CURB, \"x\""],
            ["A5", 0, 0, 0, "=SUM(1)", { "src": "design" }],
            ["2", 3, 4, 5, "DUP"]
        ]),
        "the token's rows are the original ones",
    );
    assert_eq!(
        token.block_rows_json(0),
        "[[\"1\",10,20,30,\"EP\"],[\"2\",1.5,-2,null,\"CURB, \\\"x\\\"\"],[\"A5\",0,0,0,\"=SUM(1)\",{\"src\":\"design\"}],[\"2\",3,4,5,\"DUP\"]]",
        "the autosave reads the token's block rows as they were"
    );
    // a second freeze takes the table as it is now; thaw keeps every token a snapshot (the JS frees its blocks)
    let t2 = t.freeze();
    assert_eq!((t2.count(), t2.version), (2, 4));
    t.thaw(&token);
    t.set_row(0, Pt { n: "zz".into(), x: 0.0, y: 0.0, z: None, d: "".into(), blk: None });
    assert_eq!(t.name(0).as_deref(), Some("zz"));
    same(&Value::Array(token.rows()), &Value::Array(before_rows), "the token stays a snapshot after thaw");
    assert_eq!(t2.name(0).as_deref(), Some("1b"), "the second token is a copy too: it holds the table as it was then");
    // an empty table freezes cleanly
    let empty = PointTable::from_points(Vec::new());
    let te = empty.freeze();
    assert_eq!(te.count(), 0);
    assert_eq!(te.rows().len(), 0);
    assert_eq!(te.block_count(), 0);
}
