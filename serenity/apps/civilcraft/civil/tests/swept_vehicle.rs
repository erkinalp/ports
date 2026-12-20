//! swept.js's vehicle placeholders, untrusted cleaner, steady-state radii, project record and alignment path against the
//! Node oracle (the same fixture the reference JS tests use).

use cc_civil::alignment::{Pi, build_alignment};
use cc_civil::project::js_stringify;
use cc_civil::swept::{MAX_TRAILERS, alignment_path, clean_swept, clean_vehicle, steady_radii, vehicles};
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}
fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b}");
}
fn ft_vehicle(key: &str) -> Value {
    let vs = vehicles("ft");
    vs.as_array().unwrap().iter().find(|v| v["key"] == json!(key)).cloned().map(|v| clean_vehicle(Some(&v), "ft")).unwrap()
}

#[test]
fn the_placeholder_vehicles_follow_the_node_oracle() {
    assert_eq!(MAX_TRAILERS, 3);
    same(
        &vehicles("ft"),
        &serde_json::from_str(
            r#"[{"key":"car","name":"Passenger car (placeholder)","width":7,"front":3,"wheelbase":11,"rear":5,"track":6,"maxSteer":35,"trailers":[]},{"key":"su","name":"Single-unit truck (placeholder)","width":8,"front":4,"wheelbase":20,"rear":6,"track":6.8,"maxSteer":35,"trailers":[]},{"key":"bus","name":"City bus (placeholder)","width":8.5,"front":7,"wheelbase":25,"rear":8,"track":7,"maxSteer":40,"trailers":[]},{"key":"semi","name":"Tractor-semitrailer (placeholder)","width":8.5,"front":4,"wheelbase":19,"rear":2,"track":7,"maxSteer":30,"trailers":[{"hitch":0,"wheelbase":41,"front":3,"rear":8,"width":8.5,"track":7,"maxArticulation":70}]},{"key":"cartrailer","name":"Car and trailer (placeholder)","width":7,"front":3,"wheelbase":11,"rear":5,"track":6,"maxSteer":35,"trailers":[{"hitch":5,"wheelbase":12,"front":4,"rear":3,"width":7,"track":6,"maxArticulation":80}]}]"#,
        )
        .unwrap(),
        "feet placeholders",
    );
    same(
        &vehicles("m"),
        &serde_json::from_str(
            r#"[{"key":"car","name":"Passenger car (placeholder)","width":2.13,"front":0.91,"wheelbase":3.35,"rear":1.52,"track":1.83,"maxSteer":35,"trailers":[]},{"key":"su","name":"Single-unit truck (placeholder)","width":2.44,"front":1.22,"wheelbase":6.1,"rear":1.83,"track":2.07,"maxSteer":35,"trailers":[]},{"key":"bus","name":"City bus (placeholder)","width":2.59,"front":2.13,"wheelbase":7.62,"rear":2.44,"track":2.13,"maxSteer":40,"trailers":[]},{"key":"semi","name":"Tractor-semitrailer (placeholder)","width":2.59,"front":1.22,"wheelbase":5.79,"rear":0.61,"track":2.13,"maxSteer":30,"trailers":[{"hitch":0,"wheelbase":12.5,"front":0.91,"rear":2.44,"width":2.59,"track":2.13,"maxArticulation":70}]},{"key":"cartrailer","name":"Car and trailer (placeholder)","width":2.13,"front":0.91,"wheelbase":3.35,"rear":1.52,"track":1.83,"maxSteer":35,"trailers":[{"hitch":1.52,"wheelbase":3.66,"front":1.22,"rear":0.91,"width":2.13,"track":1.83,"maxArticulation":80}]}]"#,
        )
        .unwrap(),
        "metre placeholders",
    );
    // the metre conversion rounds to two decimals (41 ft → 12.50 m)
    let m = vehicles("m");
    near(m[3]["trailers"][0]["wheelbase"].as_f64().unwrap(), 12.5, 1e-9, "41 ft in m");
}

#[test]
fn the_vehicle_cleaner_and_its_refusals() {
    // the placeholders clean as they are
    let v = ft_vehicle("semi");
    assert_eq!(v["trailers"].as_array().map(Vec::len), Some(1));
    // a negative wheelbase, a steer past 89°, a junk trailer: refused
    let car = ft_vehicle("car");
    let mut bad = car.clone();
    bad["wheelbase"] = json!(-1);
    assert!(clean_vehicle(Some(&bad), "ft").is_null());
    let mut bad = car.clone();
    bad["maxSteer"] = json!(95);
    assert!(clean_vehicle(Some(&bad), "ft").is_null());
    let mut bad = v.clone();
    bad["trailers"] = json!([{ "hitch": "x" }]);
    assert!(clean_vehicle(Some(&bad), "ft").is_null());
    // the track never wider than the vehicle
    let mut wide = car.clone();
    wide["track"] = json!(99);
    assert_eq!(clean_vehicle(Some(&wide), "ft")["track"].as_f64(), Some(7.0));
    // at most three trailers
    let mut many = v.clone();
    many["trailers"] = json!([v["trailers"][0], v["trailers"][0], v["trailers"][0], v["trailers"][0]]);
    assert_eq!(clean_vehicle(Some(&many), "ft")["trailers"].as_array().map(Vec::len), Some(3));
    // controls become spaces, the ends trimmed, the length cut to 80
    let mut named = car.clone();
    named["name"] = json!("  a\u{0}b\u{7f}c  ");
    assert_eq!(clean_vehicle(Some(&named), "ft")["name"], json!("a b c"));
    let long = "x".repeat(100);
    let mut named = car.clone();
    named["name"] = json!(long);
    assert_eq!(clean_vehicle(Some(&named), "ft")["name"].as_str().map(str::len), Some(80));
    assert!(clean_vehicle(None, "ft").is_null());
    assert!(clean_vehicle(Some(&json!("nope")), "ft").is_null());
    assert!(clean_vehicle(Some(&json!({})), "ft").is_null());
    // the output's keys and types match the reference on the clean semi
    same(
        &v,
        &serde_json::from_str(
            r#"{"name":"Tractor-semitrailer (placeholder)","width":8.5,"front":4,"wheelbase":19,"rear":2,"track":7,"maxSteer":30,"trailers":[{"hitch":0,"wheelbase":41,"front":3,"rear":8,"width":8.5,"track":7,"maxArticulation":70}]}"#,
        )
        .unwrap(),
        "the clean semi",
    );
}

#[test]
fn the_steady_radii_follow_the_node_oracle() {
    let semi = ft_vehicle("semi");
    let r = steady_radii(&semi, 60.0);
    let rear = r["rear"].as_array().unwrap();
    near(rear[0].as_f64().unwrap(), 56.91221310052878, 1e-9, "semi tractor rear");
    near(rear[1].as_f64().unwrap(), 39.4715087119811, 1e-9, "semi trailer rear");
    near(r["hitch"][0].as_f64().unwrap(), 56.91221310052878, 1e-9, "the fifth wheel at the rear axle (hitch 0)");
    let ct = ft_vehicle("cartrailer");
    let r = steady_radii(&ct, 50.0);
    near(r["rear"][0].as_f64().unwrap(), 48.774993593028796, 1e-9, "car rear");
    near(r["rear"][1].as_f64().unwrap(), 47.53945729601885, 1e-9, "trailer rear");
    near(r["hitch"][0].as_f64().unwrap(), 49.03060268852505, 1e-9, "the trailer's hitch");
    let r = steady_radii(&ft_vehicle("car"), 40.0);
    near(r["rear"][0].as_f64().unwrap(), 38.45776904605882, 1e-9, "car on R 40");
    assert_eq!(r["hitch"].as_array().map(Vec::len), Some(0));
}

#[test]
fn the_swept_record_and_the_alignment_path_follow_the_node_oracle() {
    let semi = ft_vehicle("semi");
    let rec = clean_swept(
        Some(
            &json!({ "id": "w7", "name": "  Truck\u{1} path ", "vehicle": semi, "mode": "reverse", "from": { "kind": "alignment", "id": "a12" } }),
        ),
        "ft",
    );
    assert_eq!(rec["id"], json!("w7"));
    assert_eq!(rec["name"], json!("Truck  path"));
    assert_eq!(rec["mode"], json!("reverse"));
    assert_eq!(rec["from"], json!({ "kind": "alignment", "id": "a12" }));
    // an id not w<digits> is null; the name falls back to the vehicle's; the mode defaults to forward
    let car = ft_vehicle("car");
    let rec = clean_swept(Some(&json!({ "id": "bad", "vehicle": car, "from": { "kind": "feature", "id": "f3" } })), "ft");
    assert!(rec["id"].is_null());
    assert_eq!(rec["name"], json!("Passenger car (placeholder)"));
    assert_eq!(rec["mode"], json!("forward"));
    assert_eq!(rec["from"], json!({ "kind": "feature", "id": "f3" }));
    // bad from ids (wrong kind prefix, 17 digits) and no vehicle: null
    assert!(clean_swept(Some(&json!({ "vehicle": car, "from": { "kind": "feature", "id": "x3" } })), "ft").is_null());
    assert!(clean_swept(Some(&json!({ "vehicle": car, "from": { "kind": "alignment", "id": "a12345678901234567" } })), "ft").is_null());
    assert!(clean_swept(Some(&json!({ "vehicle": car, "from": { "kind": "feature", "id": "f0123456789012345" } })), "ft").is_object());
    assert!(clean_swept(Some(&json!({ "from": { "kind": "alignment", "id": "a1" } })), "ft").is_null());
    assert!(clean_swept(None, "ft").is_null());
    // an alignment's lines and arcs as a path with bulges (+ = left)
    let x2 = 800.0 + 800.0 * 0.5f64.cos();
    let y2 = 800.0 * 0.5f64.sin();
    let al = build_alignment(
        &[
            Pi { x: 0.0, y: 0.0, r: 0.0, ..Default::default() },
            Pi { x: 800.0, y: 0.0, r: 600.0, ..Default::default() },
            Pi { x: x2, y: y2, r: 0.0, ..Default::default() },
        ],
        0.0,
    );
    same(
        &alignment_path(&al),
        &json!([
            { "x": 0.0, "y": 0.0 },
            { "x": 646.7948472673781, "y": 0.0, "b": 0.125655136575131 },
            { "x": 934.4501704299, "y": 73.4504628657764 },
            { "x": 1502.0660495122982, "y": 383.54043088336243 }
        ]),
        "the alignment path",
    );
    assert_eq!(alignment_path(&build_alignment(&[], 0.0)), json!([]));
    assert_eq!(alignment_path(&build_alignment(&[Pi { x: 0.0, y: 0.0, ..Default::default() }], 0.0)), json!([]));
}
