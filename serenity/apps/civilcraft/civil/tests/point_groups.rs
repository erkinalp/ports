//! point-groups.js (0.12 CV.8): the group rules (ranges, wildcards, source, numbers, z), the untrusted cleaner and the
//! matcher / members in point-number order.

use cc_civil::i18n::{self, F};
use cc_civil::point_groups::{
    MAX_GROUPS, add_group, bulk_edit, clean_group, clean_groups, delete_group, group_count, has_rules, member_names, members, parse_ranges,
    pnezd_csv, point_source, ranges_text, rename_group, report_csv, report_rows, update_group,
};
use cc_civil::points::Pt;
use cc_civil::project::{Project, js_stringify};
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn names(v: &[Value]) -> Vec<String> {
    v.iter().map(|p| p["n"].as_str().unwrap_or("?").to_string()).collect()
}

#[test]
fn the_point_group_rules_and_matcher() {
    assert_eq!(MAX_GROUPS, 500);
    // ranges
    assert_eq!(parse_ranges("1-100, 205"), Ok(vec![(1.0, 100.0), (205.0, 205.0)]));
    assert_eq!(parse_ranges("5"), Ok(vec![(5.0, 5.0)]));
    assert_eq!(parse_ranges("1-3;7 9-10"), Ok(vec![(1.0, 3.0), (7.0, 7.0), (9.0, 10.0)]));
    assert_eq!(parse_ranges(""), Ok(vec![]));
    assert_eq!(parse_ranges("x"), Err("x".to_string()));
    assert_eq!(parse_ranges("5-1"), Err("5-1".to_string()), "a reversed range");
    assert_eq!(parse_ranges("1-2-3"), Err("1-2-3".to_string()));
    assert_eq!(parse_ranges("1234567890123456"), Err("1234567890123456".to_string()), "16 digits");
    assert_eq!(parse_ranges("123456789012345"), Ok(vec![(123_456_789_012_345.0, 123_456_789_012_345.0)]), "15 digits");
    assert_eq!(ranges_text(&[(1.0, 100.0), (205.0, 205.0)]), "1-100, 205");
    assert_eq!(ranges_text(&[]), "");
    assert_eq!(ranges_text(&[(5.0, 5.0)]), "5");
    // cleanRules: the four texts cut, numbers kept only when valid, source any / survey / design, z bounds coerced
    same(
        &cc_civil::point_groups::clean_rules(Some(&json!({
            "code": "  EP*, TOPO ", "raw": "a; b", "numbers": "1-10, 20", "source": "design", "zMin": "1,000.5", "zMax": "", "extra": 1
        }))),
        &json!({ "code": "EP*, TOPO", "raw": "a; b", "numbers": "1-10, 20", "source": "design", "zMin": 1000.5, "zMax": null }),
        "a full rule set",
    );
    same(
        &cc_civil::point_groups::clean_rules(Some(&json!({ "numbers": "bad", "source": "x", "zMin": null, "zMax": "abc" }))),
        &json!({ "code": "", "raw": "", "numbers": "", "source": "any", "zMin": null, "zMax": null }),
        "bad numbers / source / z",
    );
    same(
        &cc_civil::point_groups::clean_rules(None),
        &json!({ "code": "", "raw": "", "numbers": "", "source": "any", "zMin": null, "zMax": null }),
        "no rules",
    );
    let z = cc_civil::point_groups::clean_rules(Some(&json!({ "zMin": "  ", "zMax": "12", "source": "survey" })));
    assert_eq!(z["zMin"].as_f64(), Some(0.0), "whitespace text is Number('') = 0");
    assert_eq!(z["zMax"].as_f64(), Some(12.0));
    assert_eq!(z["source"], json!("survey"));
    // cleanGroup: id, trimmed name or the catalog default, show !== false, deduped 40-char include / exclude
    let g = clean_group(Some(&json!({
        "id": "pg7", "name": "  Trees\u{0001} ", "show": false, "rules": { "code": "TREE" },
        "include": ["3", 4, " 3 ", "", "x\u{0001}y"], "exclude": null
    })))
    .expect("a group");
    same(
        &g,
        &json!({
            "id": "pg7", "name": "Trees", "show": false,
            "rules": { "code": "TREE", "raw": "", "numbers": "", "source": "any", "zMin": null, "zMax": null },
            "include": ["3", "4", "xy"], "exclude": []
        }),
        "the cleaned group",
    );
    let g2 = clean_group(Some(&json!({ "id": "bad", "name": "" }))).expect("a group");
    assert_eq!(g2["id"], Value::Null, "a bad id is null");
    assert_eq!(g2["name"], json!(cc_civil::i18n::t("pg.name.default", &[])), "the catalog default name");
    assert_eq!(g2["show"], json!(true));
    let g3 = clean_group(Some(&json!({ "id": "pg1", "name": null, "show": 0, "include": ["1", "1", "2", "3"] }))).expect("a group");
    assert_eq!(g3["name"], json!(cc_civil::i18n::t("pg.name.default", &[])));
    assert_eq!(g3["show"], json!(true), "only false hides");
    assert_eq!(g3["include"], json!(["1", "2", "3"]));
    assert!(clean_group(None).is_none());
    let long = clean_group(Some(&json!({ "id": "pg2", "name": "z".repeat(200) }))).expect("a group");
    assert_eq!(long["name"].as_str().unwrap().len(), 120);
    // cleanGroups: duplicate and bad ids skipped, non-array empty
    let gs = clean_groups(Some(&json!([
        { "id": "pg1", "name": "A" }, { "id": "pg1", "name": "B" }, { "id": "bad" }, { "id": "pg2", "name": "C" }
    ])));
    assert_eq!(gs.len(), 2);
    assert_eq!(gs[0]["name"], json!("A"));
    assert_eq!(gs[1]["name"], json!("C"));
    assert!(clean_groups(Some(&json!("x"))).is_empty());
    assert!(clean_groups(None).is_empty());
    // hasRules
    let hr: Vec<bool> = [
        json!({ "rules": {} }),
        json!({ "rules": { "code": "A" } }),
        json!({ "rules": { "raw": "*x*" } }),
        json!({ "rules": { "numbers": "1-2" } }),
        json!({ "rules": { "source": "design" } }),
        json!({ "rules": { "source": "any" } }),
        json!({ "rules": { "zMin": 10 } }),
        json!({ "rules": { "zMax": "10" } }),
        json!({ "rules": { "zMax": 10 } }),
        json!({}),
    ]
    .iter()
    .map(has_rules)
    .collect();
    assert_eq!(hr, vec![false, true, true, true, true, false, true, false, true, false]);
    // the points and the matching groups
    let pts = vec![
        json!({ "n": "1", "x": 0, "y": 0, "z": 100, "d": "EP TOPO" }),
        json!({ "n": "2", "x": 1, "y": 0, "z": 101, "d": "TOPO EP" }),
        json!({ "n": "10", "x": 2, "y": 0, "z": 102, "d": "CURB" }),
        json!({ "n": "3", "x": 3, "y": 0, "z": 103, "d": "EP  CURB", "blk": { "src": "design" } }),
        json!({ "n": "A5", "x": 4, "y": 0, "z": 104, "d": "tree oak" }),
        json!({ "n": "20", "x": 5, "y": 0, "z": null, "d": "EP" }),
    ];
    assert_eq!(point_source(&pts[3]), "design");
    assert_eq!(point_source(&pts[0]), "survey");
    let gs2 = vec![
        (json!({ "rules": { "code": "ep*" } }), vec!["1", "3", "20"]),
        (json!({ "rules": { "raw": "*curb*" } }), vec!["3", "10"]),
        (json!({ "rules": { "code": "EP TOPO" } }), vec!["1", "2", "3", "20"]),
        (json!({ "rules": { "code": "EP*", "raw": "*curb*" } }), vec!["3"]),
        (json!({ "rules": { "source": "design" } }), vec!["3"]),
        (json!({ "rules": { "source": "survey" } }), vec!["1", "2", "10", "20", "A5"]),
        (json!({ "rules": { "numbers": "1-5, 20" } }), vec!["1", "2", "3", "20"]),
        (json!({ "rules": { "zMin": 100, "zMax": 102 } }), vec!["1", "2", "10"]),
        (json!({ "rules": { "zMin": 100 } }), vec!["1", "2", "3", "10", "A5"]),
        (json!({ "include": ["A5", "20"], "exclude": ["1"] }), vec!["20", "A5"]),
        (json!({ "rules": { "code": "EP" }, "include": ["10"], "exclude": ["20"] }), vec!["1", "3", "10"]),
        (json!({ "rules": {} }), vec![]),
        (json!({ "rules": { "code": "t?ee" } }), vec!["A5"]),
        (json!({ "rules": { "raw": "tree *" } }), vec!["A5"]),
    ];
    for (i, (g, want)) in gs2.iter().enumerate() {
        let m = members(&pts, g);
        assert_eq!(names(&m), *want, "group {i} members");
        assert_eq!(group_count(&pts, g), want.len(), "group {i} count");
        assert_eq!(member_names(&pts, g), *want, "group {i} names");
    }
    // numeric point numbers: String(p.n) is the group number
    let num_pts = vec![json!({ "n": 2, "x": 0, "y": 0, "z": 10, "d": "EP" }), json!({ "n": 10, "x": 0, "y": 0, "z": 10, "d": "EP" })];
    let num_names: Vec<String> =
        members(&num_pts, &json!({ "rules": { "numbers": "2" } })).iter().map(|p| cc_civil::js::to_js_string(&p["n"])).collect();
    assert_eq!(num_names, vec!["2"]);
}

fn pt(n: &str, x: f64, y: f64, z: Option<f64>, d: &str, design: bool) -> Pt {
    Pt { n: n.to_string(), x, y, z, d: d.to_string(), blk: design.then(|| json!({ "src": "design" })) }
}

#[test]
fn the_reports_and_the_project_editing() {
    // the report rows, CSV and PNEZD from the Node oracle
    let pts = vec![
        json!({ "n": "10", "x": 2, "y": 10, "z": 102, "d": "CURB" }),
        json!({ "n": "2", "x": 1, "y": 20, "z": null, "d": "EP, \"x\"" }),
        json!({ "n": "A5", "x": 4, "y": 0, "z": 104, "d": "=SUM(1)", "blk": { "src": "design" } }),
        json!({ "n": "3", "x": 3, "y": 0, "z": 103, "d": "plain" }),
    ];
    let rows = report_rows(&pts);
    same(
        &Value::Array(rows.clone()),
        &json!([
            { "n": "2", "y": 20, "x": 1, "z": null, "d": "EP, \"x\"", "source": "survey" },
            { "n": "3", "y": 0, "x": 3, "z": 103, "d": "plain", "source": "survey" },
            { "n": "10", "y": 10, "x": 2, "z": 102, "d": "CURB", "source": "survey" },
            { "n": "A5", "y": 0, "x": 4, "z": 104, "d": "=SUM(1)", "source": "design" }
        ]),
        "the report rows in point-number order",
    );
    let cell = |s: &str| if s.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    let header = ["pg.c.n", "pg.c.y", "pg.c.x", "pg.c.z", "pg.c.d", "pg.c.source"]
        .iter()
        .map(|k| cell(&i18n::t(k, &[])))
        .collect::<Vec<_>>()
        .join(",");
    let want_csv = format!(
        "{header}\r\n2,20.00,1.00,,\"EP, \"\"x\"\"\",survey\r\n3,0.00,3.00,103.00,plain,survey\r\n10,10.00,2.00,102.00,CURB,survey\r\nA5,0.00,4.00,104.00,'=SUM(1),design\r\n"
    );
    assert_eq!(report_csv(&pts, Some(2)), want_csv, "the report CSV with dec 2");
    let want_def = format!(
        "{header}\r\n2,20.000,1.000,,\"EP, \"\"x\"\"\",survey\r\n3,0.000,3.000,103.000,plain,survey\r\n10,10.000,2.000,102.000,CURB,survey\r\nA5,0.000,4.000,104.000,'=SUM(1),design\r\n"
    );
    assert_eq!(report_csv(&pts, None), want_def, "the default 3 decimals");
    assert_eq!(
        pnezd_csv(&pts, Some(2)),
        "2,20.00,1.00,,\"EP, \"\"x\"\"\"\r\n3,0.00,3.00,103.00,plain\r\n10,10.00,2.00,102.00,CURB\r\nA5,0.00,4.00,104.00,'=SUM(1)\r\n",
        "the PNEZD with the formula guard"
    );
    // ---- the project side
    let mut p = Project::new();
    p.set_points(
        vec![
            pt("1", 0.0, 0.0, Some(100.0), "EP TOPO", false),
            pt("2", 1.0, 0.0, Some(101.0), "CURB", false),
            pt("3", 2.0, 0.0, None, "EP", true),
            pt("A5", 3.0, 0.0, Some(103.0), "TREE", false),
        ],
        "t.csv",
    );
    // addGroup: the pg id from the sequence, the default name with the new count, one undo step
    let g = add_group(&mut p, Some(&json!({ "name": "My group", "rules": { "code": "EP*" } }))).expect("a group");
    assert_eq!(g["id"], json!("pg1"));
    assert_eq!(g["name"], json!("My group"));
    assert_eq!(g["rules"]["code"], json!("EP*"));
    assert_eq!(g["show"], json!(true));
    assert_eq!(p.state["pointGroups"].as_array().unwrap().len(), 1);
    let g2 = add_group(&mut p, Some(&json!({}))).expect("a group");
    assert_eq!(g2["id"], json!("pg2"));
    assert_eq!(g2["name"], json!(i18n::t("pg.name", &[("n", F::from(2))])), "the default name uses the count");
    assert_eq!(p.state["pointGroups"].as_array().unwrap().len(), 2);
    // undo removes the added group; redo puts it back
    assert!(p.undo().is_some());
    assert_eq!(p.state["pointGroups"].as_array().unwrap().len(), 1);
    assert!(p.redo().is_some());
    assert_eq!(p.state["pointGroups"].as_array().unwrap().len(), 2);
    // updateGroup: the patch merged, the rules merged key by key, cleaned, one undo step
    let upd = update_group(&mut p, "pg1", Some(&json!({ "name": "  Renamed ", "rules": { "raw": "EP*" } })), None).expect("updated");
    assert_eq!(upd["name"], json!("Renamed"));
    assert_eq!(upd["rules"]["code"], json!("EP*"), "the untouched rule kept");
    assert_eq!(upd["rules"]["raw"], json!("EP*"));
    // a second patch merges the rules again: no code rule, the raw pattern anywhere in the description
    let upd2 = update_group(&mut p, "pg1", Some(&json!({ "rules": { "code": "", "raw": "*EP*" } })), None).expect("updated");
    assert_eq!(upd2["rules"]["code"], json!(""));
    assert_eq!(upd2["rules"]["raw"], json!("*EP*"));
    assert!(update_group(&mut p, "pgX", Some(&json!({ "name": "x" })), None).is_none(), "an unknown id: none");
    // renameGroup
    let ren = rename_group(&mut p, "pg2", "Second").expect("renamed");
    assert_eq!(ren["name"], json!("Second"));
    assert_eq!(p.state["pointGroups"][1]["name"], json!("Second"));
    // pg2 has no rules and no include: the matcher matches nothing
    let r2 = bulk_edit(&mut p, "pg2", Some(&json!({ "desc": { "set": "  Z  ", "prefix": "P-" } })));
    assert_eq!(r2["n"].as_f64(), Some(0.0), "a group with no rule and no include matches nothing: {r2}");
    // bulkEdit: members of pg1 (code EP* and raw EP*: points 1 and 3; the design point 3 has no elevation)
    let before_pts = p.points.clone();
    let r = bulk_edit(&mut p, "pg1", Some(&json!({ "desc": { "prefix": "X-", "suffix": "-S" }, "dz": 5 })));
    assert_eq!(r["n"].as_f64(), Some(2.0), "{r}");
    assert_eq!(p.points[0].d, "X-EP TOPO-S");
    assert_eq!(p.points[0].z, Some(105.0));
    assert_eq!(p.points[1].d, "CURB", "not a member");
    assert_eq!(p.points[1].z, Some(101.0));
    assert_eq!(p.points[2].d, "X-EP-S");
    assert_eq!(p.points[2].z, None, "a point without an elevation keeps none");
    assert_eq!(p.points[3].d, "TREE");
    assert!(p.undo().is_some());
    assert_eq!(p.points, before_pts, "one undo step restores every edited point");
    assert!(p.redo().is_some());
    // find / replace, then set (trimmed)
    let r3 = bulk_edit(&mut p, "pg1", Some(&json!({ "desc": { "find": "X-", "replace": "Y-" } })));
    assert_eq!(r3["n"].as_f64(), Some(2.0));
    assert_eq!(p.points[0].d, "Y-EP TOPO-S");
    assert_eq!(p.points[2].d, "Y-EP-S");
    let r4 = bulk_edit(&mut p, "pg1", Some(&json!({ "desc": { "set": "  New  " } })));
    assert_eq!(r4["n"].as_f64(), Some(2.0));
    assert_eq!(p.points[0].d, "New");
    assert_eq!(p.points[2].d, "New");
    // errors: a bad dz, a missing group; no change -> n 0 and no undo step
    let e1 = bulk_edit(&mut p, "pg1", Some(&json!({ "dz": "abc" })));
    assert_eq!(e1["n"].as_f64(), Some(0.0));
    assert_eq!(e1["error"], json!(i18n::t("pg.err.dz", &[])));
    let e2 = bulk_edit(&mut p, "gone", None);
    assert_eq!(e2["n"].as_f64(), Some(0.0));
    assert_eq!(e2["error"], json!(i18n::t("pg.err.gone", &[])));
    let undo_len = p.undo_stack.len();
    let r5 = bulk_edit(&mut p, "pg1", Some(&json!({ "dz": 0 })));
    assert_eq!(r5["n"].as_f64(), Some(0.0), "nothing changes: no edit, no undo step");
    assert_eq!(p.undo_stack.len(), undo_len);
    let r6 = bulk_edit(&mut p, "pg1", Some(&json!({ "desc": { "set": "New" } })));
    assert_eq!(r6["n"].as_f64(), Some(0.0), "the same description: nothing changes");
    // deleteGroup: removes the group, the key goes with the last one, unknown id false
    assert!(delete_group(&mut p, "pg1"));
    assert_eq!(p.state["pointGroups"].as_array().unwrap().len(), 1);
    assert!(delete_group(&mut p, "pg2"));
    assert!(p.state.get("pointGroups").is_none(), "the last group removes the key");
    assert!(!delete_group(&mut p, "pg2"));
    assert!(!delete_group(&mut p, "nope"));
}
