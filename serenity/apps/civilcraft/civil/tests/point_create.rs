//! point-create.js (MW.485): the survey-arithmetic point construction — polar / turned, the crossings of bearings,
//! distances and a bearing with a distance, the station-offset helpers, the interval and between points, the number
//! runs and adding the points in one undo step.

use cc_civil::alignment::{Pi, build_alignment};
use cc_civil::i18n;
use cc_civil::point_create::{
    MAX_ROWS, PARALLEL, TANGENT, add_points, at_interval, bearing_bearing, bearing_distance, between, distance_distance, number_for, polar,
    slope_z, station_offset_point, turned,
};
use cc_civil::points::Pt;
use cc_civil::project::{Project, js_stringify};
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b}");
}

#[test]
fn the_point_create_geometry_and_numbers() {
    assert_eq!((PARALLEL, TANGENT, MAX_ROWS), (1e-9, 1e-9, 5000));
    // polar and turned
    same(&polar(Some(&json!({ "x": 100, "y": 200 })), std::f64::consts::FRAC_PI_2, 50.0), &json!({ "x": 100, "y": 250 }), "polar");
    near(turned(std::f64::consts::FRAC_PI_2, 90.0, None), 0.0, 1e-12, "turned right");
    near(turned(std::f64::consts::FRAC_PI_2, 90.0, Some("left")), std::f64::consts::PI, 1e-12, "turned left");
    near(turned(0.0, 30.0, Some("x")), -0.523_598_775_598_298_8, 1e-12, "an unknown side turns right");
    // bearing-bearning
    same(
        &bearing_bearing(Some(&json!({ "x": 0, "y": 0 })), 0.0, Some(&json!({ "x": 10, "y": 10 })), std::f64::consts::FRAC_PI_2),
        &json!({ "ok": true, "points": [{ "x": 10, "y": 0, "a": 10, "b": -10 }] }),
        "two bearings cross",
    );
    assert_eq!(bearing_bearing(Some(&json!({ "x": 0, "y": 0 })), 0.0, Some(&json!({ "x": 10, "y": 10 })), 0.0)["why"], json!("parallel"));
    assert_eq!(bearing_bearing(Some(&json!({ "x": 0, "y": 0 })), 0.0, None, std::f64::consts::FRAC_PI_2)["why"], json!("input"));
    assert_eq!(
        bearing_bearing(
            Some(&json!({ "x": 0, "y": 0 })),
            std::f64::consts::FRAC_PI_4,
            Some(&json!({ "x": 10, "y": 10 })),
            std::f64::consts::FRAC_PI_4
        )["why"],
        json!("parallel")
    );
    // distance-distance
    let dd = distance_distance(Some(&json!({ "x": 0, "y": 0 })), 10.0, Some(&json!({ "x": 10, "y": 0 })), 10.0);
    assert_eq!(dd["ok"], json!(true));
    near(dd["points"][0]["x"].as_f64().unwrap(), 5.0, 1e-9, "dd0 x");
    near(dd["points"][0]["y"].as_f64().unwrap(), 8.660_254_037_844_387, 1e-9, "dd0 y (left)");
    near(dd["points"][1]["y"].as_f64().unwrap(), -8.660_254_037_844_387, 1e-9, "dd1 y (right)");
    assert_eq!(distance_distance(Some(&json!({ "x": 0, "y": 0 })), 1.0, Some(&json!({ "x": 10, "y": 0 })), 1.0)["why"], json!("apart"));
    assert_eq!(distance_distance(Some(&json!({ "x": 0, "y": 0 })), 10.0, Some(&json!({ "x": 1, "y": 0 })), 2.0)["why"], json!("inside"));
    same(
        &distance_distance(Some(&json!({ "x": 0, "y": 0 })), 5.0, Some(&json!({ "x": 10, "y": 0 })), 5.0),
        &json!({ "ok": true, "points": [{ "x": 5, "y": 0 }], "tangent": true }),
        "tangent circles",
    );
    assert_eq!(distance_distance(Some(&json!({ "x": 0, "y": 0 })), 5.0, Some(&json!({ "x": 0, "y": 0 })), 5.0)["why"], json!("same"));
    assert_eq!(distance_distance(Some(&json!({ "x": 0, "y": 0 })), -1.0, Some(&json!({ "x": 1, "y": 0 })), 2.0)["why"], json!("input"));
    // bearing-distance
    same(
        &bearing_distance(Some(&json!({ "x": 0, "y": 0 })), 0.0, Some(&json!({ "x": 10, "y": 0 })), 4.0),
        &json!({ "ok": true, "points": [{ "x": 6, "y": 0, "a": 6 }, { "x": 14, "y": 0, "a": 14 }] }),
        "two crossings, nearer first",
    );
    same(
        &bearing_distance(Some(&json!({ "x": 0, "y": 0 })), 0.0, Some(&json!({ "x": 10, "y": 0 })), 2.0),
        &json!({ "ok": true, "points": [{ "x": 8, "y": 0, "a": 8 }, { "x": 12, "y": 0, "a": 12 }] }),
        "r = 2",
    );
    assert_eq!(bearing_distance(Some(&json!({ "x": 0, "y": 0 })), 0.0, Some(&json!({ "x": 10, "y": 5 })), 1.0)["why"], json!("miss"));
    assert_eq!(bearing_distance(Some(&json!({ "x": 0, "y": 0 })), 0.0, Some(&json!({ "x": 10, "y": 5 })), 2.0)["why"], json!("miss"));
    same(
        &bearing_distance(Some(&json!({ "x": 0, "y": 0 })), 0.0, Some(&json!({ "x": 10, "y": 5 })), 5.0),
        &json!({ "ok": true, "points": [{ "x": 10, "y": 0, "a": 10 }], "tangent": true }),
        "the line grazes the circle",
    );
    // slopeZ
    assert_eq!(slope_z(100.0, 50.0, 2.5).as_f64(), Some(101.25));
    assert_eq!(slope_z(100.0, f64::NAN, 2.0), Value::Null);
    assert_eq!(slope_z(0.0, 0.0, 0.0).as_f64(), Some(0.0));
    // between
    let a = json!({ "x": 0, "y": 0, "z": 10 });
    let b = json!({ "x": 10, "y": 0, "z": 20 });
    same(
        &between(Some(&a), Some(&b), Some(&json!({ "count": 4 }))),
        &json!({ "ok": true, "rows": [
            { "x": 2, "y": 0, "z": 12, "t": 0.2 }, { "x": 4, "y": 0, "z": 14, "t": 0.4 },
            { "x": 6, "y": 0, "z": 16, "t": 0.6 }, { "x": 8, "y": 0, "z": 18, "t": 0.8 }
        ] }),
        "count 4",
    );
    same(
        &between(Some(&a), Some(&b), Some(&json!({ "spacing": 3 }))),
        &json!({ "ok": true, "rows": [
            { "x": 3, "y": 0, "z": 13, "t": 0.3 }, { "x": 6, "y": 0, "z": 16, "t": 0.6 }, { "x": 9, "y": 0, "z": 19, "t": 0.9 }
        ] }),
        "spacing 3",
    );
    same(
        &between(Some(&a), Some(&b), Some(&json!({ "spacing": 4 }))),
        &json!({ "ok": true, "rows": [{ "x": 4, "y": 0, "z": 14, "t": 0.4 }, { "x": 8, "y": 0, "z": 18, "t": 0.8 }] }),
        "spacing 4",
    );
    assert_eq!(
        between(Some(&json!({ "x": 0, "y": 0 })), Some(&json!({ "x": 0, "y": 0 })), Some(&json!({ "count": 2 })))["why"],
        json!("same")
    );
    same(
        &between(Some(&json!({ "x": 0, "y": 0 })), Some(&json!({ "x": 10, "y": 0 })), Some(&json!({ "count": 1 }))),
        &json!({ "ok": true, "rows": [{ "x": 5, "y": 0, "z": null, "t": 0.5 }] }),
        "count 1: the midpoint, no z",
    );
    assert_eq!(between(Some(&a), Some(&b), Some(&json!({ "spacing": 0 })))["why"], json!("step"));
    assert_eq!(between(Some(&a), Some(&b), Some(&json!({ "spacing": 20 })))["why"], json!("short"));
    assert_eq!(
        between(Some(&json!({ "x": 0, "y": 0 })), Some(&json!({ "x": 1, "y": 0 })), Some(&json!({ "spacing": 1 })))["why"],
        json!("short")
    );
    assert_eq!(between(Some(&a), Some(&b), Some(&json!({ "count": 0 })))["why"], json!("count"));
    assert_eq!(between(Some(&a), Some(&b), Some(&json!({ "count": 5000 })))["why"], json!("many"));
    // numberFor
    let pts: Vec<Value> = ["1", "2", "5", "12"].iter().map(|n| json!({ "n": n })).collect();
    let names = |v: Vec<Value>| -> Vec<String> { v.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect() };
    assert_eq!(names(number_for(&pts, Some(&Value::Null), 3)), vec!["13", "14", "15"], "no range");
    assert_eq!(names(number_for(&pts, Some(&json!({ "from": 10, "to": 20 })), 3)), vec!["13", "14", "15"], "the range");
    assert_eq!(names(number_for(&pts, Some(&json!({ "from": 1, "to": 2 })), 2)), vec!["13", "14"], "a full range falls to the survey rule");
    let only_a = vec![json!({ "n": "A" })];
    assert_eq!(names(number_for(&only_a, None, 3)), vec!["1", "2", "3"], "a table with no whole numbers");
    // ---- the alignment helpers
    let al =
        build_alignment(&[Pi { x: 0.0, y: 0.0, r: 0.0, ..Default::default() }, Pi { x: 100.0, y: 0.0, r: 0.0, ..Default::default() }], 0.0);
    assert!(al.errors.is_empty());
    let so = station_offset_point(Some(&al), 10.0, 5.0);
    assert_eq!(so["ok"], json!(true));
    near(so["x"].as_f64().unwrap(), 10.0, 1e-9, "station 10, offset 5: x");
    near(so["y"].as_f64().unwrap(), -5.0, 1e-9, "station 10, offset 5: y (right is negative)");
    near(so["dir"].as_f64().unwrap(), 0.0, 1e-9, "dir");
    let so2 = station_offset_point(Some(&al), 10.0, -3.0);
    near(so2["y"].as_f64().unwrap(), 3.0, 1e-9, "a negative offset is left");
    assert_eq!(station_offset_point(Some(&al), 120.0, 0.0)["why"], json!("range"));
    assert_eq!(station_offset_point(Some(&al), f64::NAN, 0.0)["why"], json!("number"));
    assert_eq!(station_offset_point(None, 10.0, 0.0)["why"], json!("line"));
    // atInterval: every step from from, the last row at to exactly
    let iv = at_interval(Some(&al), 0.0, 100.0, 30.0, 0.0, None);
    assert_eq!(iv["ok"], json!(true));
    let stas: Vec<f64> = iv["rows"].as_array().unwrap().iter().map(|r| r["sta"].as_f64().unwrap()).collect();
    assert_eq!(stas, vec![0.0, 30.0, 60.0, 90.0, 100.0], "the short last step is the end itself");
    let iv2 = at_interval(Some(&al), 0.0, 100.0, 25.0, 0.0, None);
    let stas2: Vec<f64> = iv2["rows"].as_array().unwrap().iter().map(|r| r["sta"].as_f64().unwrap()).collect();
    assert_eq!(stas2, vec![0.0, 25.0, 50.0, 75.0, 100.0]);
    let zf = |sta: f64| 10.0 + sta;
    let iv3 = at_interval(Some(&al), 0.0, 100.0, 30.0, 5.0, Some(&zf));
    assert_eq!(iv3["rows"][0]["z"].as_f64(), Some(10.0));
    assert_eq!(iv3["rows"][4]["z"].as_f64(), Some(110.0));
    near(iv3["rows"][1]["y"].as_f64().unwrap(), -5.0, 1e-9, "offset 5");
    assert_eq!(at_interval(Some(&al), 0.0, 100.0, 0.0, 0.0, None)["why"], json!("step"));
    assert_eq!(at_interval(Some(&al), 50.0, 40.0, 10.0, 0.0, None)["why"], json!("order"));
    assert_eq!(at_interval(Some(&al), -1.0, 50.0, 10.0, 0.0, None)["why"], json!("range"));
    assert_eq!(at_interval(Some(&al), 0.0, 101.0, 10.0, 0.0, None)["why"], json!("range"));
    assert_eq!(at_interval(Some(&al), 0.0, 100.0, 0.01, 0.0, None)["why"], json!("many"));
    assert_eq!(at_interval(Some(&al), f64::NAN, 50.0, 10.0, 0.0, None)["why"], json!("number"));
    // ---- addPoints
    let mut p = Project::new();
    p.set_points(
        vec![
            Pt { n: "1".into(), x: 0.0, y: 0.0, z: None, d: "G".into(), blk: None },
            Pt { n: "2".into(), x: 1.0, y: 0.0, z: None, d: "G".into(), blk: None },
            Pt { n: "5".into(), x: 2.0, y: 0.0, z: None, d: "G".into(), blk: None },
        ],
        "t.csv",
    );
    let rows = json!([{ "x": 1, "y": 2, "z": 3 }, { "x": 4, "y": 5 }]);
    let res = add_points(&mut p, Some(&rows), "DSG", None, Some(&json!({ "from": 10, "to": 20 })));
    assert_eq!(res["ok"], json!(true), "{res}");
    assert_eq!(res["points"].as_array().unwrap().len(), 2);
    assert_eq!(res["points"][0]["n"], json!("10"));
    assert_eq!(res["points"][1]["n"], json!("11"));
    assert_eq!(res["points"][0]["z"].as_f64(), Some(3.0));
    assert_eq!(res["points"][1]["z"], Value::Null);
    assert_eq!(res["points"][0]["d"], json!("DSG"));
    assert_eq!(res["points"][0]["blk"], json!({ "src": "design" }));
    assert_eq!(p.points.len(), 5);
    assert_eq!(p.points[3].n, "10");
    assert_eq!(p.points[4].n, "11");
    assert!(p.undo().is_some());
    assert_eq!(p.points.len(), 3, "one undo step takes the whole set back");
    // the project's own design range when none is given; the explicit null range uses the survey rule
    p.change("range", &mut |s: &mut Value| {
        s["designRange"] = json!({ "from": 100, "to": 200 });
    });
    let r2 = add_points(&mut p, Some(&json!([{ "x": 7, "y": 8 }])), "D", None, None);
    assert_eq!(r2["points"][0]["n"], json!("100"), "the project's design range");
    let r3 = add_points(&mut p, Some(&json!([{ "x": 7, "y": 8 }])), "D", None, Some(&Value::Null));
    assert_eq!(r3["points"][0]["n"], json!("101"), "an explicit null range: the next survey number (100 is now taken)");
    // no rows, and a bad coordinate
    same(
        &add_points(&mut p, Some(&json!([])), "D", None, None),
        &json!({ "ok": false, "why": "none", "message": i18n::t("cp.err.none", &[]) }),
        "nothing to place",
    );
    let bad = add_points(&mut p, Some(&json!([{ "x": "bad", "y": 2 }])), "D", None, None);
    assert_eq!(bad["ok"], json!(false));
    assert_eq!(bad["why"], json!("check"));
    assert_eq!(bad["message"], json!(i18n::t("pt.edit.coord", &[])));
    assert_eq!(bad["errors"]["xy"], json!(i18n::t("pt.edit.coord", &[])));
    // one point uses the singular undo label (no crash), a custom label is accepted
    let r4 = add_points(&mut p, Some(&json!([{ "x": 7, "y": 8 }])), "D", Some("My label"), None);
    assert_eq!(r4["ok"], json!(true));
}
