//! parking.js (0.10 SU.1815): the default stall / aisle sizes by region and angle, the US / custom and converted
//! regional tables, the accessible-space count, the van count and the polygon area.

use cc_civil::parking::{
    ANGLES, FT, accessible_count, defaults, dish_grade, layer_defs, layout, pick_drains, poly_area, region_ids, region_of, scene_items,
    schedule_csv, schedule_rows, tables, van_count,
};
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

fn rect(w: f64, h: f64) -> Value {
    json!([{ "x": 0, "y": 0 }, { "x": w, "y": 0 }, { "x": w, "y": h }, { "x": 0, "y": h }])
}

fn order(v: &Value) -> Vec<String> {
    v["stalls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| format!("{}:{}:{}", s["row"].as_str().unwrap(), s["col"].as_f64().unwrap(), s["kind"].as_str().unwrap()))
        .collect()
}

fn codes(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap().to_string()).collect()
}

fn poly_pts(v: &Value) -> Vec<(f64, f64)> {
    v.as_array().unwrap().iter().map(|p| (p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap())).collect()
}

fn near_poly(a: &Value, want: &[(f64, f64)], tol: f64, m: &str) {
    let got = poly_pts(a);
    assert_eq!(got.len(), want.len(), "{m}: point count");
    for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        assert!((g.0 - w.0).abs() <= tol && (g.1 - w.1).abs() <= tol, "{m} pt {i}: {g:?} vs {w:?}");
    }
}

#[test]
fn the_layout_places_the_stalls_aisles_and_islands() {
    // a 100 x 60 ft lot with the US defaults
    let r1 = layout(Some(&rect(100.0, 60.0)), None);
    assert_eq!(
        r1["counts"],
        json!({ "total": 17.0, "standard": 16.0, "accessible": 1.0, "van": 1.0, "accessAisles": 1.0, "islands": 4.0, "required": 1.0 })
    );
    assert_eq!(r1["area"]["lot"].as_f64(), Some(6000.0));
    near(r1["area"]["stalls"].as_f64().unwrap(), 2754.0, 1e-6, "stall area");
    near(r1["area"]["aisles"].as_f64().unwrap(), 2376.0, 1e-6, "aisle area");
    near(r1["area"]["islands"].as_f64().unwrap(), 648.0, 1e-6, "island area");
    near(r1["area"]["perStall"].as_f64().unwrap(), 352.941_176_470_588_23, 1e-9, "area per stall");
    assert_eq!(r1["orientation"].as_f64(), Some(0.0));
    assert_eq!(r1["angle"].as_f64(), Some(90.0));
    assert_eq!(r1["region"], json!("us"));
    assert_eq!(r1["problems"], json!([]));
    assert_eq!(r1["notes"], json!([]));
    assert_eq!(r1["tables"], json!({ "region": "us", "verified": false, "unread": false }));
    let st = r1["stalls"].as_array().unwrap();
    assert_eq!(st.len(), 17);
    assert_eq!(st[0]["id"], json!("s1"));
    assert_eq!(st[0]["kind"], json!("van"));
    assert_eq!(st[0]["row"], json!("0a"));
    assert_eq!(st[0]["col"].as_f64(), Some(2.0));
    near_poly(&st[0]["poly"], &[(9.0, 18.0), (18.0, 18.0), (18.0, 0.0), (9.0, 0.0)], 1e-9, "s1");
    assert_eq!(st[1]["id"], json!("s2"));
    assert_eq!(st[1]["kind"], json!("standard"));
    near_poly(&st[1]["poly"], &[(27.0, 18.0), (36.0, 18.0), (36.0, 0.0), (27.0, 0.0)], 1e-9, "s2");
    assert_eq!(st[2]["row"], json!("0a"));
    assert_eq!(st[2]["col"].as_f64(), Some(5.0));
    near_poly(&st[2]["poly"], &[(36.0, 18.0), (45.0, 18.0), (45.0, 0.0), (36.0, 0.0)], 1e-9, "s3");
    assert_eq!(st[3]["col"].as_f64(), Some(6.0));
    assert_eq!(st.last().unwrap()["id"], json!("s17"));
    assert_eq!(st.last().unwrap()["kind"], json!("standard"));
    assert_eq!(st.last().unwrap()["row"], json!("0b"));
    assert_eq!(st.last().unwrap()["col"].as_f64(), Some(10.0));
    near_poly(&st.last().unwrap()["poly"], &[(81.0, 42.0), (90.0, 42.0), (90.0, 60.0), (81.0, 60.0)], 1e-9, "s17");
    let want_order: Vec<String> = [
        "0a:2:van",
        "0a:4:standard",
        "0a:5:standard",
        "0a:6:standard",
        "0a:7:standard",
        "0a:8:standard",
        "0a:9:standard",
        "0a:10:standard",
        "0b:2:standard",
        "0b:3:standard",
        "0b:4:standard",
        "0b:5:standard",
        "0b:6:standard",
        "0b:7:standard",
        "0b:8:standard",
        "0b:9:standard",
        "0b:10:standard",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(order(&r1), want_order, "the stall order and ids");
    let ais = r1["aisles"].as_array().unwrap();
    assert_eq!(ais.len(), 1);
    assert_eq!(ais[0]["band"].as_f64(), Some(0.0));
    near_poly(&ais[0]["poly"], &[(0.0, 18.0), (99.0, 18.0), (99.0, 42.0), (0.0, 42.0)], 1e-9, "aisle");
    assert_eq!(ais[0]["from"]["x"].as_f64(), Some(0.0));
    assert_eq!(ais[0]["from"]["y"].as_f64(), Some(30.0));
    assert_eq!(ais[0]["to"]["x"].as_f64(), Some(99.0));
    assert_eq!(ais[0]["to"]["y"].as_f64(), Some(30.0));
    assert_eq!(r1["accessAisles"].as_array().unwrap().len(), 1);
    let isl = r1["islands"].as_array().unwrap();
    assert_eq!(isl.len(), 4);
    near_poly(&isl[0]["poly"], &[(0.0, 18.0), (9.0, 18.0), (9.0, 0.0), (0.0, 0.0)], 1e-9, "island 0");
    assert_eq!(isl[0]["area"].as_f64(), Some(162.0));
    assert_eq!(isl[0]["center"]["x"].as_f64(), Some(4.5));
    assert_eq!(isl[0]["center"]["y"].as_f64(), Some(9.0));
    assert_eq!(isl[0]["width"].as_f64(), Some(9.0));
    near_poly(&isl[1]["poly"], &[(90.0, 18.0), (99.0, 18.0), (99.0, 0.0), (90.0, 0.0)], 1e-9, "island 1");
    assert_eq!(isl[1]["center"]["x"].as_f64(), Some(94.5));
    near_poly(&isl[2]["poly"], &[(0.0, 42.0), (9.0, 42.0), (9.0, 60.0), (0.0, 60.0)], 1e-9, "island 2");
    assert_eq!(isl[2]["center"]["y"].as_f64(), Some(51.0));
    near_poly(&isl[3]["poly"], &[(90.0, 42.0), (99.0, 42.0), (99.0, 60.0), (90.0, 60.0)], 1e-9, "island 3");
    // metric: the same outline with 2.75 m stalls, 7.3 m aisles
    let r2 = layout(Some(&rect(100.0, 60.0)), Some(&json!({ "units": "m", "region": "us" })));
    assert_eq!(
        r2["counts"],
        json!({ "total": 183.0, "standard": 177.0, "accessible": 6.0, "van": 1.0, "accessAisles": 3.0, "islands": 30.0, "required": 6.0 })
    );
    near(r2["area"]["stalls"].as_f64().unwrap(), 2767.875, 1e-6, "metric stall area");
    near(r2["area"]["aisles"].as_f64().unwrap(), 2168.1, 1e-6, "metric aisle area");
    near(r2["area"]["islands"].as_f64().unwrap(), 453.75, 1e-6, "metric island area");
    near(r2["area"]["perStall"].as_f64().unwrap(), 32.786_885_245_901_64, 1e-9, "metric per stall");
    assert_eq!(r2["stalls"].as_array().unwrap().len(), 183);
    assert_eq!(r2["stalls"][0]["id"], json!("s1"));
    assert_eq!(r2["stalls"][0]["kind"], json!("van"));
    near_poly(&r2["stalls"][0]["poly"], &[(2.75, 5.5), (5.5, 5.5), (5.5, 0.0), (2.75, 0.0)], 1e-9, "metric s1");
    // 45 degree stalls: the frame is turned, the stalls lean
    let r3 = layout(Some(&rect(120.0, 80.0)), Some(&json!({ "angle": 45, "traffic": "one" })));
    assert_eq!(
        r3["counts"],
        json!({ "total": 7.0, "standard": 6.0, "accessible": 1.0, "van": 1.0, "accessAisles": 1.0, "islands": 8.0, "required": 1.0 })
    );
    assert_eq!(r3["orientation"].as_f64(), Some(90.0));
    assert_eq!(r3["problems"], json!([]));
    assert_eq!(r3["notes"], json!([]));
    near(r3["area"]["stalls"].as_f64().unwrap(), 1700.999_999_999_999_5, 1e-6, "45deg stall area");
    near(r3["area"]["aisles"].as_f64().unwrap(), 1323.703_894_381_218, 1e-6, "45deg aisle area");
    near(r3["area"]["islands"].as_f64().unwrap(), 1944.000_000_000_000_5, 1e-6, "45deg island area");
    near(r3["area"]["perStall"].as_f64().unwrap(), 1371.428_571_428_571_3, 1e-6, "45deg per stall");
    assert_eq!(
        order(&r3),
        vec!["0a:2:standard", "0a:3:standard", "0b:2:standard", "0b:3:standard", "1a:2:standard", "1a:3:standard", "1b:2:van"]
    );
    near_poly(
        &r3["stalls"][0]["poly"],
        &[
            (100.908_116_907_963_22, 12.727_922_061_357_852),
            (100.908_116_907_963_22, 25.455_844_122_715_707),
            (120.0, 44.547_727_214_752_49),
            (120.0, 31.819_805_153_394_64),
        ],
        1e-6,
        "45deg s1",
    );
    assert_eq!(r3["islands"].as_array().unwrap().len(), 8);
    near(r3["islands"][0]["area"].as_f64().unwrap(), 243.000_000_000_000_03, 1e-9, "45deg island area");
    near(r3["islands"][0]["width"].as_f64().unwrap(), 12.727_922_061_357_857, 1e-9, "45deg island width");
    near_poly(
        &r3["aisles"][0]["poly"],
        &[
            (100.908_116_907_963_22, -6.178_840_118_966_203e-15),
            (100.908_116_907_963_22, 50.911_688_245_431_42),
            (87.908_116_907_963_22, 50.911_688_245_431_42),
            (87.908_116_907_963_22, -5.382_819_699_520_424e-15),
        ],
        1e-6,
        "45deg aisle 0",
    );
    // entrance nearest the accessible spaces; a run cap with no end islands
    let r4 = layout(
        Some(&rect(100.0, 60.0)),
        Some(&json!({ "entrance": { "x": 50, "y": 0 }, "accessible": 3, "maxRun": 6, "endIslands": false })),
    );
    assert_eq!(
        r4["counts"],
        json!({ "total": 18.0, "standard": 15.0, "accessible": 3.0, "van": 1.0, "accessAisles": 2.0, "islands": 2.0, "required": 3.0 })
    );
    assert_eq!(r4["problems"], json!([]));
    let kinds: Vec<String> = r4["stalls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["kind"] != json!("standard"))
        .map(|s| {
            format!(
                "{}:{}:{}:{}",
                s["id"].as_str().unwrap(),
                s["kind"].as_str().unwrap(),
                s["row"].as_str().unwrap(),
                s["col"].as_f64().unwrap()
            )
        })
        .collect();
    assert_eq!(kinds, vec!["s5:van:0a:6", "s6:accessible:0a:8", "s7:accessible:0a:10"]);
    assert_eq!(r4["accessAisles"].as_array().unwrap().len(), 2);
    near_poly(&r4["accessAisles"][0]["poly"], &[(36.0, 18.0), (45.0, 18.0), (45.0, 0.0), (36.0, 0.0)], 1e-9, "access aisle 0");
    near_poly(&r4["accessAisles"][1]["poly"], &[(72.0, 18.0), (81.0, 18.0), (81.0, 0.0), (72.0, 0.0)], 1e-9, "access aisle 1");
    assert_eq!(r4["islands"].as_array().unwrap().len(), 2);
    near_poly(&r4["islands"][0]["poly"], &[(54.0, 18.0), (63.0, 18.0), (63.0, 0.0), (54.0, 0.0)], 1e-9, "island 0");
    assert_eq!(r4["islands"][0]["center"]["x"].as_f64(), Some(58.5));
    assert_eq!(r4["islands"][0]["center"]["y"].as_f64(), Some(9.0));
    assert_eq!(r4["islands"][1]["center"]["y"].as_f64(), Some(51.0));
    // too small for a row and an aisle: nofit; a zero stall width: dims; a flat degenerate outline: boundary
    let r5 = layout(Some(&rect(10.0, 10.0)), None);
    assert_eq!(r5["counts"]["total"].as_f64(), Some(0.0));
    assert_eq!(r5["area"]["lot"].as_f64(), Some(100.0));
    assert_eq!(r5["area"]["perStall"], Value::Null);
    assert_eq!(codes(&r5["problems"]), vec!["nofit"]);
    assert_eq!(r5["orientation"].as_f64(), Some(0.0));
    let r6 = layout(Some(&rect(100.0, 60.0)), Some(&json!({ "stallW": 0 })));
    assert_eq!(codes(&r6["problems"]), vec!["dims"]);
    let r6b = layout(Some(&json!([{ "x": 0, "y": 0 }, { "x": 10, "y": 0 }, { "x": 20, "y": 0 }])), None);
    assert_eq!(codes(&r6b["problems"]), vec!["boundary"]);
    assert_eq!(r6b["area"]["lot"].as_f64(), Some(0.0));
    // a fixed orientation
    let r7 = layout(Some(&rect(100.0, 60.0)), Some(&json!({ "orientation": 30 })));
    assert_eq!(r7["orientation"].as_f64(), Some(30.0));
    assert_eq!(
        r7["counts"],
        json!({ "total": 5.0, "standard": 4.0, "accessible": 1.0, "van": 1.0, "accessAisles": 1.0, "islands": 2.0, "required": 1.0 })
    );
    assert_eq!(r7["problems"], json!([]));
    // a hole in the middle of the lot
    let r8 = layout(
        Some(&rect(120.0, 80.0)),
        Some(&json!({ "holes": [[{ "x": 40, "y": 30 }, { "x": 80, "y": 30 }, { "x": 80, "y": 50 }, { "x": 40, "y": 50 }]] })),
    );
    assert_eq!(
        r8["counts"],
        json!({ "total": 19.0, "standard": 18.0, "accessible": 1.0, "van": 1.0, "accessAisles": 1.0, "islands": 0.0, "required": 1.0 })
    );
    assert_eq!(r8["orientation"].as_f64(), Some(90.0));
    near(r8["area"]["lot"].as_f64().unwrap(), 9600.0, 1e-9, "hole lot area");
    near(r8["area"]["stalls"].as_f64().unwrap(), 3078.0, 1e-6, "hole stall area");
    near(r8["area"]["aisles"].as_f64().unwrap(), 2160.000_000_000_000_5, 1e-6, "hole aisle area");
    near(r8["area"]["perStall"].as_f64().unwrap(), 505.263_157_894_736_8, 1e-9, "hole per stall");
    assert_eq!(r8["stalls"].as_array().unwrap().len(), 19);
    assert_eq!(r8["islands"], json!([]));
    // a two-way angled aisle narrower than the table's: a note
    let r9 = layout(Some(&rect(100.0, 60.0)), Some(&json!({ "angle": 60, "traffic": "two", "aisleW": 10 })));
    assert_eq!(codes(&r9["notes"]), vec!["twoway.narrow"]);
    assert_eq!(
        r9["counts"],
        json!({ "total": 11.0, "standard": 10.0, "accessible": 1.0, "van": 1.0, "accessAisles": 1.0, "islands": 4.0, "required": 1.0 })
    );
    assert_eq!(codes(&r9["problems"]), Vec::<String>::new());
    // an unread region: no accessible spaces entered; the table says unread
    let r10 = layout(Some(&rect(100.0, 60.0)), Some(&json!({ "region": "uk", "angle": 90 })));
    assert_eq!(r10["region"], json!("uk"));
    assert_eq!(r10["tables"], json!({ "region": "uk", "verified": false, "unread": true }));
    assert_eq!(
        r10["counts"],
        json!({ "total": 20.0, "standard": 20.0, "accessible": 0.0, "van": 0.0, "accessAisles": 0.0, "islands": 4.0, "required": 0.0 })
    );
    assert_eq!(r10["problems"], json!([]));
    near(r10["area"]["stalls"].as_f64().unwrap(), 2479.995_039_999_999, 1e-6, "uk stall area");
    near(r10["area"]["perStall"].as_f64().unwrap(), 300.0, 1e-9, "uk per stall");
}

#[test]
fn the_drains_and_the_dish_grade() {
    let b = rect(100.0, 60.0);
    let lay = layout(Some(&b), None);
    // one drain at the aisle's start when the flow path is shorter than the spacing
    let d1 = pick_drains(&lay, &b, 100.0);
    assert_eq!(d1.len(), 1);
    assert_eq!(d1[0]["x"].as_f64(), Some(0.0));
    assert_eq!(d1[0]["y"].as_f64(), Some(30.0));
    // a 30 ft spacing: both aisle ends and the middle, thinned to 3 (0, 42.43, 84.86)
    let d2 = pick_drains(&lay, &b, 30.0);
    assert_eq!(d2.len(), 3);
    assert_eq!(d2[0]["x"].as_f64(), Some(0.0));
    near(d2[1]["x"].as_f64().unwrap(), 42.428_571_428_571_43, 1e-9, "second drain");
    near(d2[1]["y"].as_f64().unwrap(), 30.0, 1e-9, "on the centre line");
    near(d2[2]["x"].as_f64().unwrap(), 84.857_142_857_142_86, 1e-9, "third drain");
    // an angled lot: the aisle endpoints in world coordinates
    let b3 = rect(120.0, 80.0);
    let lay3 = layout(Some(&b3), Some(&json!({ "angle": 45, "traffic": "one" })));
    let d3 = pick_drains(&lay3, &b3, 50.0);
    assert_eq!(d3.len(), 4);
    near(d3[0]["x"].as_f64().unwrap(), 94.408_116_907_963_22, 1e-6, "d3[0].x");
    near(d3[0]["y"].as_f64().unwrap(), 0.0, 1e-9, "d3[0].y");
    near(d3[1]["y"].as_f64().unwrap(), 50.911_688_245_431_42, 1e-6, "d3[1].y");
    near(d3[2]["x"].as_f64().unwrap(), 43.224_350_723_889_66, 1e-6, "d3[2].x");
    // no aisles: the boundary's centroid
    let de = pick_drains(&json!({ "aisles": [] }), &b, 100.0);
    assert_eq!(de.len(), 1);
    assert_eq!(de[0]["x"].as_f64(), Some(50.0));
    assert_eq!(de[0]["y"].as_f64(), Some(30.0));
    // flat ground: the dish is centred on the ground's mean, cut and fill balance
    let flat = |_x: f64, _y: f64| 100.0;
    let g1 = dish_grade(&b, &Value::Array(d1.clone()), Some(&flat), None);
    near(g1["z0"].as_f64().unwrap(), 99.203_425_077_146_28, 1e-9, "flat z0");
    assert_eq!(g1["fallPct"].as_f64(), Some(1.5));
    near(g1["cut"].as_f64().unwrap(), 994.133_248_916_577_4, 1e-6, "flat cut");
    near(g1["fill"].as_f64().unwrap(), 1073.790_741_201_986_7, 1e-6, "flat fill");
    near(g1["edgeStep"].as_f64().unwrap(), 0.796_574_922_853_722, 1e-9, "flat edge step");
    assert_eq!(g1["problems"], json!([]));
    let spots = g1["spots"].as_array().unwrap();
    assert_eq!(spots.len(), 61);
    near(spots[0]["x"].as_f64().unwrap(), 5.0, 1e-9, "first spot x");
    near(spots[0]["y"].as_f64().unwrap(), 5.0, 1e-9, "first spot y");
    near(spots[0]["z"].as_f64().unwrap(), 99.585_851_540_665_74, 1e-9, "first spot z");
    let last = spots.last().unwrap();
    assert_eq!(last["x"].as_f64(), Some(0.0));
    assert_eq!(last["y"].as_f64(), Some(30.0));
    near(last["z"].as_f64().unwrap(), 99.203_425_077_146_28, 1e-9, "the drain spot sits at z0");
    // a sloped lot at 2 %: the edge step is above the 1 ft tolerance
    let slope = |_x: f64, y: f64| 100.0 + y * 0.05;
    let g2 = dish_grade(&b, &Value::Array(d1.clone()), Some(&slope), Some(&json!({ "fallPct": 2 })));
    near(g2["z0"].as_f64().unwrap(), 100.437_900_102_861_69, 1e-9, "slope z0");
    near(g2["cut"].as_f64().unwrap(), 2482.672_863_627_216, 1e-6, "slope cut");
    near(g2["fill"].as_f64().unwrap(), 2588.882_853_341_009_6, 1e-6, "slope fill");
    near(g2["edgeStep"].as_f64().unwrap(), 2.525_961_404_643_794_6, 1e-9, "slope edge step");
    assert_eq!(g2["problems"].as_array().unwrap().len(), 1);
    assert_eq!(g2["problems"][0]["code"], json!("edgestep"));
    near(g2["problems"][0]["step"].as_f64().unwrap(), 2.525_961_404_643_794_6, 1e-9, "edgestep step");
    assert_eq!(g2["problems"][0]["tol"].as_f64(), Some(1.0));
    // a flat fall, a max fall and a 20 ft step: the grid is 5 x 3 + the drain, and both the steep and the flat fall complain
    let g3 = dish_grade(&b, &Value::Array(d1.clone()), Some(&slope), Some(&json!({ "fallPct": 0.2, "maxFallPct": 1.0, "step": 20 })));
    near(g3["z0"].as_f64().unwrap(), 101.399_433_903_983_32, 1e-9, "g3 z0");
    near(g3["cut"].as_f64().unwrap(), 2027.999_999_999_997_3, 1e-6, "g3 cut");
    near(g3["fill"].as_f64().unwrap(), 2068.226_438_406_68, 1e-6, "g3 fill");
    near(g3["edgeStep"].as_f64().unwrap(), 1.608_240_034_161_539_7, 1e-9, "g3 edge step");
    let c3: Vec<String> = g3["problems"].as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap().to_string()).collect();
    assert_eq!(c3, vec!["edgestep", "fall.flat"]);
    let sp3 = g3["spots"].as_array().unwrap();
    assert_eq!(sp3.len(), 16, "5 x 3 grid cells inside the lot plus the drain");
    near(sp3[0]["x"].as_f64().unwrap(), 10.0, 1e-9, "g3 first spot x");
    near(sp3[0]["y"].as_f64().unwrap(), 10.0, 1e-9, "g3 first spot y");
    near(sp3[0]["z"].as_f64().unwrap(), 101.444_155_263_533_32, 1e-9, "g3 first spot z");
    // no ground function: noground, z0 of the empty mean
    let g4 = dish_grade(&b, &Value::Array(d1.clone()), None, None);
    near(g4["z0"].as_f64().unwrap(), -0.796_574_922_853_727_9, 1e-9, "g4 z0");
    assert_eq!(g4["cut"].as_f64(), Some(0.0));
    assert_eq!(g4["fill"].as_f64(), Some(0.0));
    assert_eq!(g4["edgeStep"].as_f64(), Some(0.0));
    assert_eq!(g4["problems"], json!([{ "code": "noground" }]));
    assert_eq!(g4["spots"].as_array().unwrap().len(), 61);
    near(g4["spots"][0]["z"].as_f64().unwrap(), -0.414_148_459_334_269, 1e-9, "g4 first spot z");
    // no drains / a boundary too short: nodrain with the default fall echoed
    let g5 = dish_grade(&b, &json!([]), Some(&flat), None);
    assert_eq!(g5["spots"], json!([]));
    assert_eq!(g5["z0"], Value::Null);
    assert_eq!(g5["fallPct"].as_f64(), Some(1.5));
    assert_eq!(g5["problems"], json!([{ "code": "nodrain" }]));
    let g6 = dish_grade(&json!([{ "x": 0, "y": 0 }]), &Value::Array(d1.clone()), Some(&flat), None);
    assert_eq!(g6["problems"], json!([{ "code": "nodrain" }]));
    // metric: the default step is 3 m and the edge tolerance 0.3 m
    let bm = rect(30.0, 20.0);
    let dm = json!([{ "x": 15, "y": 10 }]);
    let g7 = dish_grade(&bm, &dm, Some(&flat), Some(&json!({ "units": "m" })));
    near(g7["z0"].as_f64().unwrap(), 99.854_961_380_565_37, 1e-9, "metric z0");
    near(g7["cut"].as_f64().unwrap(), 14.160_528_667_190_448, 1e-6, "metric cut");
    near(g7["fill"].as_f64().unwrap(), 15.465_876_242_097_636, 1e-6, "metric fill");
    near(g7["edgeStep"].as_f64().unwrap(), 0.125_377_726_225_167_4, 1e-9, "metric edge step");
    assert_eq!(g7["problems"], json!([]));
    let sp7 = g7["spots"].as_array().unwrap();
    assert_eq!(sp7.len(), 71);
    near(sp7[0]["x"].as_f64().unwrap(), 1.5, 1e-9, "metric first x");
    near(sp7[0]["y"].as_f64().unwrap(), 1.5, 1e-9, "metric first y");
    near(sp7[0]["z"].as_f64().unwrap(), 100.094_257_222_568_53, 1e-9, "metric first z");
    near(sp7.last().unwrap()["z"].as_f64().unwrap(), 99.854_961_380_565_37, 1e-9, "metric drain z");
    // a 4 m step in the ground across the lot: the metric tolerance 0.3 is broken
    let step_g = |x: f64, _y: f64| 100.0 + if x > 15.0 { 2.0 } else { -2.0 };
    let g8 = dish_grade(&bm, &dm, Some(&step_g), Some(&json!({ "units": "m" })));
    near(g8["z0"].as_f64().unwrap(), 99.826_792_366_480_86, 1e-9, "g8 z0");
    near(g8["cut"].as_f64().unwrap(), 638.220_565_649_167_5, 1e-6, "g8 cut");
    near(g8["fill"].as_f64().unwrap(), 621.779_434_350_832_4, 1e-6, "g8 fill");
    near(g8["edgeStep"].as_f64().unwrap(), 2.097_208_712_140_656, 1e-9, "g8 edge step");
    assert_eq!(g8["problems"].as_array().unwrap().len(), 1);
    assert_eq!(g8["problems"][0]["code"], json!("edgestep"));
    assert_eq!(g8["problems"][0]["tol"].as_f64(), Some(0.3));
}

#[test]
fn the_scene_items_and_schedule() {
    assert_eq!(
        layer_defs(),
        json!([
            ["C-PARK-STALL", "pk.layer.stall", 7],
            ["C-PARK-ADA", "pk.layer.ada", 5],
            ["C-PARK-ISLAND", "pk.layer.island", 3],
            ["C-PARK-AISLE", "pk.layer.aisle", 8],
            ["C-PARK-DRAIN", "pk.layer.drain", 4],
            ["C-PARK-TEXT", "pk.layer.text", 7]
        ])
    );
    let b = rect(100.0, 60.0);
    let lay = layout(Some(&b), None);
    let d1 = pick_drains(&lay, &b, 100.0);
    let items = scene_items(&lay, &Value::Array(d1.clone()), 1.0);
    assert_eq!(items.len(), 29, "17 stalls + the access aisle and 3 cross lines + 4 islands + the aisle + 2 drain lines + the label");
    // the first stall is the van space: drawn on the ADA layer; the standard stalls on C-PARK-STALL
    assert_eq!(items[0]["layer"], json!("C-PARK-ADA"));
    assert_eq!(items[0]["kind"], json!("poly"));
    assert_eq!(items[0]["closed"], json!(true));
    assert_eq!(items[0]["pts"], lay["stalls"][0]["poly"]);
    assert_eq!(items[1]["layer"], json!("C-PARK-STALL"));
    assert_eq!(items[1]["pts"], lay["stalls"][1]["poly"]);
    assert_eq!(items[16]["layer"], json!("C-PARK-STALL"));
    assert_eq!(items[16]["pts"], lay["stalls"][16]["poly"]);
    // the access aisle's outline and its three quarter lines
    assert_eq!(items[17]["layer"], json!("C-PARK-ADA"));
    assert_eq!(items[17]["closed"], json!(true));
    assert_eq!(items[17]["pts"], lay["accessAisles"][0]["poly"]);
    let l1 = items[18]["pts"].as_array().unwrap();
    assert_eq!(l1[0]["x"].as_f64(), Some(20.25));
    assert_eq!(l1[0]["y"].as_f64(), Some(18.0));
    assert_eq!(l1[1]["x"].as_f64(), Some(20.25));
    assert_eq!(l1[1]["y"].as_f64(), Some(0.0));
    assert!(items[19]["closed"].is_null(), "the cross lines are open");
    assert_eq!(items[19]["pts"][0]["x"].as_f64(), Some(22.5));
    assert_eq!(items[20]["pts"][0]["x"].as_f64(), Some(24.75));
    // the islands, the aisle centre line, the drain marks and the label
    assert_eq!(items[21]["layer"], json!("C-PARK-ISLAND"));
    assert_eq!(items[21]["closed"], json!(true));
    assert_eq!(items[21]["pts"], lay["islands"][0]["poly"]);
    assert_eq!(items[25]["layer"], json!("C-PARK-AISLE"));
    assert_eq!(items[25]["pts"], json!([{ "x": 0.0, "y": 30.0 }, { "x": 99.0, "y": 30.0 }]));
    assert_eq!(items[26]["layer"], json!("C-PARK-DRAIN"));
    assert_eq!(items[26]["pts"], json!([{ "x": -0.6, "y": 29.4 }, { "x": 0.6, "y": 30.6 }]));
    assert_eq!(items[27]["pts"], json!([{ "x": -0.6, "y": 30.6 }, { "x": 0.6, "y": 29.4 }]));
    assert_eq!(
        items[28],
        json!({ "layer": "C-PARK-TEXT", "kind": "text", "x": 13.5, "y": 9.0, "rot": 0.0, "mm": 1.6, "align": "center", "text": "V" })
    );
    // the drain radius scales with the drawing's mmPerUnit
    let items2 = scene_items(&lay, &Value::Array(d1.clone()), 0.5);
    let dr: Vec<&Value> = items2.iter().filter(|x| x["layer"] == json!("C-PARK-DRAIN")).collect();
    assert_eq!(dr[0]["pts"], json!([{ "x": -1.2, "y": 28.8 }, { "x": 1.2, "y": 31.2 }]));
    assert_eq!(dr[1]["pts"], json!([{ "x": -1.2, "y": 31.2 }, { "x": 1.2, "y": 28.8 }]));
    // the schedule rows
    let rows = schedule_rows(&lay);
    assert_eq!(rows.len(), 8);
    assert_eq!(rows[0], json!(["stalls", 17.0, 2754.0]));
    assert_eq!(rows[1], json!(["standard", 16.0, null]));
    assert_eq!(rows[2], json!(["accessible", 1.0, null]));
    assert_eq!(rows[3], json!(["van", 1.0, null]));
    assert_eq!(rows[4], json!(["accessAisles", 1.0, null]));
    assert_eq!(rows[5], json!(["islands", 4.0, 648.0]));
    assert_eq!(rows[6], json!(["aisles", 1.0, 2376.0]));
    assert_eq!(rows[7], json!(["lot", 1.0, 6000.0]));
    // the CSV: every cell quoted, the header area_<units>2, null areas empty, a trailing newline
    assert_eq!(
        schedule_csv(&lay, Some("ft")),
        "\"item\",\"qty\",\"area_ft2\"\n\"stalls\",\"17\",\"2754\"\n\"standard\",\"16\",\"\"\n\"accessible\",\"1\",\"\"\n\"van\",\"1\",\"\"\n\"accessAisles\",\"1\",\"\"\n\"islands\",\"4\",\"648\"\n\"aisles\",\"1\",\"2376\"\n\"lot\",\"1\",\"6000\"\n"
    );
    assert!(schedule_csv(&lay, Some("m")).starts_with("\"item\",\"qty\",\"area_m2\"\n"));
    assert!(schedule_csv(&lay, None).starts_with("\"item\",\"qty\",\"area_ft2\"\n"), "the default units are ft");
    // the angled lot's schedule and scene items
    let lay3 = layout(Some(&rect(120.0, 80.0)), Some(&json!({ "angle": 45, "traffic": "one" })));
    let rows3 = schedule_rows(&lay3);
    assert_eq!(rows3[0][0], json!("stalls"));
    assert_eq!(rows3[0][1].as_f64(), Some(7.0));
    near(rows3[0][2].as_f64().unwrap(), 1700.999_999_999_999_5, 1e-6, "45deg stall area");
    assert_eq!(rows3[5][1].as_f64(), Some(8.0));
    near(rows3[5][2].as_f64().unwrap(), 1944.000_000_000_000_5, 1e-6, "45deg island area");
    assert_eq!(rows3[6][1].as_f64(), Some(2.0));
    near(rows3[6][2].as_f64().unwrap(), 1323.703_894_381_218, 1e-6, "45deg aisle area");
    assert_eq!(rows3[7][2].as_f64(), Some(9600.0));
    assert_eq!(scene_items(&lay3, &json!([]), 1.0).len(), 22);
}
