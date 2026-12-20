//! point-groups.js (0.12 CV.8): the group rules (ranges, wildcards, source, numbers, z), the untrusted cleaner and the
//! matcher / members in point-number order.

use cc_civil::point_groups::{
    clean_group, clean_groups, group_count, has_rules, member_names, members, parse_ranges, point_source, ranges_text,
    MAX_GROUPS,
};
use cc_civil::project::js_stringify;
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
    let num_names: Vec<String> = members(&num_pts, &json!({ "rules": { "numbers": "2" } })).iter().map(|p| cc_civil::js::to_js_string(&p["n"])).collect();
    assert_eq!(num_names, vec!["2"]);
}
