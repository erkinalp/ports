//! corridor.js's parts model and targets: the presets (urban / rural, ft / m), the untrusted parts cleaner, the
//! pavement courses and their defaults, the sides, the normal-crown and lane-run helpers, `cleanTargets` and
//! `sectionHit` (the node oracle from test-civilcraft-assembly.mjs / test-civilcraft-ifc.mjs's cleanLayers).

use cc_civil::corridor_parts::*;
use serde_json::{Value, json};

fn types(v: &[Value]) -> String {
    v.iter().map(|q| q["type"].as_str().unwrap_or("?").to_string()).collect::<Vec<_>>().join(",")
}

#[test]
fn presets_and_the_untrusted_parts_cleaner() {
    let u = preset_parts("urban", "ft");
    assert_eq!(types(&u), "lane,lane,gutter,curb,strip,walk,daylight", "urban: lane, lane, gutter, curb, strip, walk, daylight");
    let r = preset_parts("rural", "m");
    assert_eq!(types(&r), "lane,shoulder,daylight", "rural: lane, shoulder, daylight");
    assert_eq!(r[0]["w"].as_f64(), Some(3.6), "3.6 m lane");
    assert_eq!(r[1]["w"].as_f64(), Some(1.2), "1.2 m shoulder");
    assert_eq!(u[3]["h"].as_f64(), Some(0.5), "0.5 ft curb");
    assert_eq!(u[6]["cut"].as_f64(), Some(2.0), "daylight cut");
    let c = clean_parts(
        Some(&json!([{ "type": "walk", "w": "x", "slope": 9 }, { "type": "bogus" }, { "type": "daylight", "cut": 2, "fill": 3 },
            { "type": "lane", "w": -4, "slope": 0.02 }, { "type": "curb", "h": 99, "w": 0.5 }, null,
            { "type": "daylight", "cut": 5, "fill": 5 }, { "type": "lane", "w": 12, "slope": 0.02 }])),
        "ft",
    )
    .expect("a list");
    assert_eq!(c.len(), 5, "unknown types and a second daylight dropped: {}", types(&c));
    assert_eq!(c[4]["type"], json!("daylight"), "the daylight moved last");
    assert_eq!(c.iter().filter(|q| q["type"] == json!("daylight")).count(), 1, "one daylight");
    assert_eq!(c[0]["w"].as_f64(), Some(5.0), "a bad width falls back to the default");
    assert_eq!(c[0]["slope"].as_f64(), Some(-0.02), "and a bad slope");
    assert_eq!(c[1]["w"].as_f64(), Some(12.0), "an out-of-range width too");
    assert_eq!(c[1]["slope"].as_f64(), Some(0.02), "the slope stays");
    assert_eq!(c[2]["h"].as_f64(), Some(0.5), "an out-of-range height too");
    assert_eq!(c[2]["w"].as_f64(), Some(0.5), "the curb width");
    assert_eq!(c[2]["drop"].as_f64(), Some(0.0), "no drop by default");
    assert!(clean_parts(Some(&json!("x")), "ft").is_none(), "not a list → null");
    assert!(clean_sides(Some(&json!({ "L": [], "R": [] })), "ft").is_none(), "neither side filled → null");
    let one = clean_sides(Some(&json!({ "L": [{ "type": "lane" }] })), "ft").expect("one side is enough");
    assert_eq!(one["L"].as_array().unwrap().len(), 1, "the lane");
    assert_eq!(one["R"].as_array().unwrap().len(), 0, "the other side empty");
    let many = clean_parts(Some(&Value::Array(vec![json!({ "type": "lane", "w": 1, "slope": 0.02 }); 80])), "ft").expect("a list");
    assert_eq!(many.len(), MAX_PARTS, "at most MAX_PARTS parts");
}

#[test]
fn layers_defaults_targets_and_the_section_hit() {
    let ly = clean_layers(
        Some(
            &json!([{ "name": "A", "t": 0.1, "course": "base" }, { "t": -1 }, { "name": "x".repeat(99), "material": "M", "t": 0.2, "course": "mud" },
            null, { "t": 9 }]),
        ),
        "m",
    );
    assert_eq!(ly.len(), 2, "a bad thickness dropped in metres (t 9 > 5): {ly:?}");
    assert_eq!(ly[0]["name"], json!("A"));
    assert_eq!(ly[0]["material"], json!(""), "a missing material is empty");
    assert_eq!(ly[0]["t"].as_f64(), Some(0.1));
    assert_eq!(ly[0]["course"], json!("base"));
    assert_eq!(ly[1]["name"], json!("x".repeat(60)), "names cut to 60");
    assert_eq!(ly[1]["course"], json!("other"), "an unknown kind = other");
    let ft = clean_layers(Some(&json!([{ "name": "A", "t": 0.33, "course": "base" }, { "name": "B", "t": 17 }])), "ft");
    assert_eq!(ft.len(), 1, "17 ft is thicker than the 16 ft cap");
    assert_eq!(default_layer("ft"), json!({ "name": "", "material": "", "t": 0.33, "course": "base" }));
    assert_eq!(default_layer("m")["t"].as_f64(), Some(0.1));
    let dp: Vec<String> = ["lane", "shoulder", "gutter", "curb", "strip", "walk", "daylight", "x"]
        .iter()
        .map(|t| default_part(t, "ft").map_or_else(|| "null".to_string(), |v| v.to_string()))
        .collect();
    assert_eq!(default_part("lane", "ft").unwrap()["w"].as_f64(), Some(12.0));
    assert_eq!(default_part("gutter", "ft").unwrap()["slope"].as_f64(), Some(0.08));
    assert_eq!(default_part("curb", "ft").unwrap()["drop"].as_f64(), Some(0.0));
    assert_eq!(default_part("strip", "ft").unwrap()["slope"].as_f64(), Some(-0.02));
    assert_eq!(default_part("daylight", "ft").unwrap()["fill"].as_f64(), Some(3.0));
    assert!(default_part("x", "ft").is_none(), "an unknown type has no default: {dp:?}");
    // normal-crown and lane-run
    let parts = json!({ "L": preset_parts("urban", "ft"), "R": json!([]) });
    assert!((nc_of(Some(&json!({ "parts": parts }))) - 0.02).abs() < 1e-12, "the first lane's slope");
    assert!((nc_of(Some(&json!({ "laneSlope": 0.03 }))) - 0.03).abs() < 1e-12);
    assert!((nc_of(Some(&json!({}))) - 0.02).abs() < 1e-12, "the simple assembly's lane slope");
    let both = json!({ "L": preset_parts("urban", "ft"), "R": preset_parts("rural", "ft") });
    assert!((lane_run_width(Some(&json!({ "parts": both }))) - 24.0).abs() < 1e-12, "two 12 ft lanes");
    assert!((lane_run_width(Some(&json!({ "lane": 14 }))) - 14.0).abs() < 1e-12);
    assert!((lane_run_width(Some(&json!({}))) - 12.0).abs() < 1e-12);
    // targets: one per side / kind / point, known sources only
    let tg = clean_targets(Some(&json!([
        { "side": "L", "what": "width", "part": "eop", "from": { "kind": "alignment", "id": "a1" } },
        { "side": "L", "what": "width", "part": "eop", "from": { "kind": "feature", "id": "f2" } },
        { "side": "R", "what": "elev", "part": "sh", "from": { "kind": "corridor", "id": "a2", "line": "EOP_R" } },
        { "side": "R", "what": "elev", "part": "sh", "from": { "kind": "corridor", "id": "a2", "line": "BAD" } },
        { "side": "X", "what": "width", "part": "eop", "from": { "kind": "alignment", "id": "a1" } },
        { "side": "L", "what": "elev", "part": "eop", "from": { "kind": "offset", "id": "oa3" } },
        { "side": "R", "what": "width", "part": "eop", "from": { "kind": "feature", "id": "f1" } }
    ])));
    assert_eq!(
        Value::Array(tg.clone()),
        json!([
            { "side": "L", "what": "width", "part": "eop", "from": { "kind": "alignment", "id": "a1" } },
            { "side": "R", "what": "elev", "part": "sh", "from": { "kind": "corridor", "id": "a2", "line": "EOP_R" } },
            { "side": "L", "what": "elev", "part": "eop", "from": { "kind": "offset", "id": "oa3" } },
            { "side": "R", "what": "width", "part": "eop", "from": { "kind": "feature", "id": "f1" } }
        ])
    );
    assert!(clean_targets(Some(&json!("x"))).is_empty(), "not a list → none");
    // sectionHit: the first crossing of the ray with the polyline, z interpolated along the segment
    let line = vec![json!({ "x": 10, "y": -5, "z": 90 }), json!({ "x": 10, "y": 5, "z": 110 })];
    let (t, z) = section_hit(0.0, 0.0, 1.0, 0.0, &line).expect("a crossing");
    assert!((t - 10.0).abs() < 1e-12 && (z - 100.0).abs() < 1e-12, "t 10, z 100: {t} {z}");
    assert!(section_hit(0.0, 0.0, -1.0, 0.0, &line).is_none(), "behind the ray: no hit");
    let line2 = vec![json!({ "x": 10, "y": 0, "z": 90 }), json!({ "x": 10, "y": 10, "z": 110 })];
    let (t2, z2) = section_hit(0.0, 0.0, 1.0, 0.0, &line2).expect("the endpoint hit");
    assert!((t2 - 10.0).abs() < 1e-12 && (z2 - 90.0).abs() < 1e-12, "at u = 0: t 10, z 90");
    let par = vec![json!({ "x": 0, "y": 5, "z": 1 }), json!({ "x": 20, "y": 5, "z": 2 })];
    assert!(section_hit(0.0, 0.0, 1.0, 0.0, &par).is_none(), "a parallel line is no hit");
}
