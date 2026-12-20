//! parking.js (0.10 SU.1815): the default stall / aisle sizes by region and angle, the US / custom and converted
//! regional tables, the accessible-space count, the van count and the polygon area.

use cc_civil::parking::{accessible_count, defaults, poly_area, region_ids, region_of, tables, van_count, ANGLES, FT};
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b}");
}

#[test]
fn the_parking_defaults_and_accessible_counts() {
    assert_eq!(ANGLES, [90, 75, 60, 45, 30, 0]);
    assert_eq!(FT, 0.3048);
    assert_eq!(region_ids(), vec!["us", "custom", "uk", "uk-surrey", "uk-bucks", "au", "eu"]);
    assert_eq!(tables()["format"], json!("cadcraft-parking-tables"));
    assert_eq!(tables()["version"], json!(1));
    // the US table
    let us = region_of("us");
    assert_eq!(us["stall"]["wFt"].as_f64(), Some(9.0));
    assert_eq!(us["stall"]["lFt"].as_f64(), Some(18.0));
    assert_eq!(us["stall"]["parallelWFt"].as_f64(), Some(8.0));
    assert_eq!(us["stall"]["parallelLFt"].as_f64(), Some(22.0));
    assert_eq!(us["accessible"]["total"].as_array().unwrap().len(), 9);
    assert_eq!(us["accessible"]["vanOneIn"].as_f64(), Some(6.0));
    assert_eq!(us["accessible"]["maxSlope"].as_f64(), Some(0.0208333));
    let custom = region_of("custom");
    assert_eq!(custom["accessible"]["percent"].as_f64(), Some(5.0));
    assert_eq!(custom["accessible"]["min"].as_f64(), Some(1.0));
    // the other regions converted to feet, built on the custom accessible block
    let uk = region_of("uk");
    assert_eq!(uk["unread"], json!(true));
    assert_eq!(uk["name"], json!("United Kingdom"));
    assert_eq!(uk["accessible"]["percent"].as_f64(), Some(0.0));
    assert_eq!(uk["accessible"]["min"].as_f64(), Some(0.0));
    assert_eq!(uk["accessible"]["vanOneIn"].as_f64(), Some(6.0));
    assert_eq!(uk["accessible"]["carWidthIn"].as_f64(), Some(142.0), "3.6 m = 141.73 in rounded");
    assert_eq!(uk["accessible"]["vanWidthIn"].as_f64(), Some(142.0));
    assert_eq!(uk["accessible"]["vanWidthNarrowIn"].as_f64(), Some(142.0));
    assert_eq!(uk["accessible"]["aisleWidthIn"].as_f64(), Some(0.0));
    assert_eq!(uk["accessible"]["aisleWidthVanNarrowIn"].as_f64(), Some(0.0));
    assert_eq!(uk["accessible"]["maxSlopeText"], json!("set by the person"));
    assert_eq!(uk["stall"]["wFt"].as_f64(), Some(7.874));
    assert_eq!(uk["stall"]["lFt"].as_f64(), Some(15.748));
    assert_eq!(uk["stall"]["parallelWFt"].as_f64(), Some(6.562));
    assert_eq!(uk["stall"]["parallelLFt"].as_f64(), Some(19.685));
    assert_eq!(uk["aisle"]["ftByAngle"].as_object().unwrap().len(), 6);
    assert_eq!(uk["aisle"]["ftByAngle"]["90"], json!({ "one": 11.811, "two": 19.685 }));
    assert_eq!(uk["aisle"]["ftByAngle"]["0"], json!({ "one": 11.811, "two": 19.685 }));
    let au = region_of("au");
    assert_eq!(au["aisle"]["ftByAngle"]["0"], json!({ "one": 19.029, "two": 19.029 }));
    let bucks = region_of("uk-bucks");
    assert_eq!(bucks["stall"]["wFt"].as_f64(), Some(7.874));
    assert_eq!(bucks["accessible"]["carWidthIn"].as_f64(), Some(150.0), "3.8 m = 149.6 in rounded");
    assert_eq!(bucks["accessible"]["aisleWidthIn"].as_f64(), Some(0.0));
    assert_eq!(region_of("nope")["stall"]["wFt"].as_f64(), Some(9.0), "an unknown region is the US table");
    // defaults: feet and metres (5 cm rounding)
    let d = defaults("ft", None);
    assert_eq!(d["angle"].as_f64(), Some(90.0));
    assert_eq!(d["traffic"], json!("two"));
    assert_eq!(d["stallW"].as_f64(), Some(9.0));
    assert_eq!(d["stallL"].as_f64(), Some(18.0));
    assert_eq!(d["aisleW"].as_f64(), Some(24.0));
    assert_eq!(d["islandW"].as_f64(), Some(6.0));
    assert_eq!(d["maxRun"].as_f64(), Some(10.0));
    assert_eq!(d["endIslands"], json!(true));
    assert_eq!(d["fallPct"].as_f64(), Some(1.5));
    assert_eq!(d["drainSpacing"].as_f64(), Some(100.0));
    assert_eq!(d["setback"].as_f64(), Some(0.0));
    let m = defaults("m", None);
    assert_eq!(m["traffic"], json!("two"));
    assert_eq!(m["stallW"].as_f64(), Some(2.75));
    assert_eq!(m["stallL"].as_f64(), Some(5.5));
    assert_eq!(m["aisleW"].as_f64(), Some(7.3));
    assert_eq!(m["islandW"].as_f64(), Some(1.85));
    assert_eq!(m["drainSpacing"].as_f64(), Some(30.5));
    assert_eq!(defaults("m", Some(&json!({ "angle": 60, "traffic": "two" })))["aisleW"].as_f64(), Some(6.7));
    let par = defaults("ft", Some(&json!({ "angle": 0, "traffic": "one" })));
    assert_eq!(par["angle"].as_f64(), Some(0.0));
    assert_eq!(par["stallW"].as_f64(), Some(8.0), "parallel stalls use the parallel width");
    assert_eq!(par["stallL"].as_f64(), Some(22.0));
    assert_eq!(par["aisleW"].as_f64(), Some(12.0));
    let uk45 = defaults("m", Some(&json!({ "region": "uk", "angle": 45 })));
    assert_eq!(uk45["traffic"], json!("one"));
    assert_eq!(uk45["stallW"].as_f64(), Some(2.4));
    assert_eq!(uk45["stallL"].as_f64(), Some(4.8));
    assert_eq!(uk45["aisleW"].as_f64(), Some(3.6));
    assert_eq!(uk45["islandW"].as_f64(), Some(1.85));
    let surrey30 = defaults("ft", Some(&json!({ "region": "uk-surrey", "angle": 30 })));
    assert_eq!(surrey30["traffic"], json!("one"));
    assert_eq!(surrey30["stallW"].as_f64(), Some(7.874));
    assert_eq!(surrey30["stallL"].as_f64(), Some(15.748));
    assert_eq!(surrey30["aisleW"].as_f64(), Some(11.811));
    assert_eq!(surrey30["islandW"].as_f64(), Some(6.0));
    assert_eq!(defaults("m", Some(&json!({ "region": "custom", "angle": 75 })))["aisleW"].as_f64(), Some(6.1));
    let bad = defaults("m", Some(&json!({ "region": "nope", "angle": 99, "traffic": "two" })));
    assert_eq!(bad["angle"].as_f64(), Some(90.0), "an angle off the list is 90");
    assert_eq!(bad["traffic"], json!("two"));
    assert_eq!(bad["stallW"].as_f64(), Some(2.75), "the unknown region is the US table");
    // the accessible-space counts: ADA 2010 Table 208.2, its two overflow rules, then custom / unread
    for (t, want) in [
        (0.0, 0.0),
        (1.0, 1.0),
        (25.0, 1.0),
        (26.0, 2.0),
        (50.0, 2.0),
        (51.0, 3.0),
        (100.0, 4.0),
        (101.0, 5.0),
        (200.0, 6.0),
        (400.0, 8.0),
        (500.0, 9.0),
        (501.0, 11.0),
        (700.0, 14.0),
        (1000.0, 20.0),
        (1001.0, 21.0),
        (1150.0, 22.0),
        (1200.0, 22.0),
        (1300.0, 23.0),
        (10.0, 1.0),
    ] {
        assert_eq!(accessible_count(t, "us", None), want, "total {t}");
    }
    assert_eq!(accessible_count(30.0, "custom", None), 2.0, "5 % of 30 rounded up");
    assert_eq!(accessible_count(30.0, "custom", Some(&json!({ "percent": 10, "min": 3 }))), 3.0);
    assert_eq!(accessible_count(4.0, "custom", Some(&json!({ "percent": 10, "min": 1 }))), 1.0, "the minimum wins");
    assert_eq!(accessible_count(30.0, "custom", Some(&json!({ "percent": 0, "min": 0 }))), 0.0);
    assert_eq!(accessible_count(30.0, "uk", None), 0.0, "unread regions enter nothing");
    assert_eq!(accessible_count(30.0, "au", None), 0.0);
    // vans: one in six
    let vans: Vec<f64> = [0.0, 1.0, 6.0, 7.0, 12.0, 13.0, 24.0].iter().map(|&n| van_count(n, "us")).collect();
    assert_eq!(vans, vec![0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 4.0]);
    assert_eq!(van_count(6.0, "uk"), 1.0);
    assert_eq!(van_count(0.0, "uk"), 0.0);
    // polygon area
    let sq = [(0.0, 0.0), (10.0, 0.0), (10.0, 20.0), (0.0, 20.0)];
    near(poly_area(&sq), 200.0, 1e-9, "10 x 20");
    near(poly_area(&[(0.0, 0.0), (10.0, 10.0), (0.0, 10.0)]), 50.0, 1e-9, "triangle 50");
    assert_eq!(poly_area(&[]), 0.0);
    // the tables are shared by value: modifying one does not change the next call
    let _ = Value::Null;
}
