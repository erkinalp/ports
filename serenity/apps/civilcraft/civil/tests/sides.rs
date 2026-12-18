//! cc-civil's `sides.js` against a node run of the frozen 0.14.0 module (`app/sides.js` with the en catalog): the
//! parsers and labels, cleaned / set settings, wall runs and quantities, plan items, solids and warnings.

use cc_civil::sides as sd;
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b}");
}

#[test]
fn parsing_and_labels() {
    let p = sd::parse_slope;
    near(p("3").unwrap_or(f64::NAN), 3.0, 1e-12, "3");
    near(p("3:1").unwrap_or(f64::NAN), 3.0, 1e-12, "3:1");
    near(p("33%").unwrap_or(f64::NAN), 3.0303030303030303, 1e-12, "33%");
    near(p("18.4°").unwrap_or(f64::NAN), 3.006110903495367, 1e-12, "18.4°");
    assert_eq!(p("vertical"), Some(0.0));
    assert_eq!(p("abc"), None);
    near(p("3,5").unwrap_or(f64::NAN), 3.5, 1e-12, "comma decimal");
    assert_eq!(p(""), None);
    assert_eq!(sd::slope_label(3.0), "3.00:1 (33.3 %, 18.4°)");
    assert_eq!(sd::slope_label(0.0), "Vertical");
    assert_eq!(sd::slope_label(0.5), "0.50:1 (200.0 %, 63.4°)");
    assert_eq!(sd::side_defaults("m"), json!({ "wallT": 0.3, "wallLimit": 1.0, "maxSlope": null }));
    assert_eq!(sd::side_defaults("ft"), json!({ "wallT": 1.0, "wallLimit": 3.3, "maxSlope": null }));
}

#[test]
fn cleaning_and_setting_sides() {
    let c = sd::clean_sides(
        Some(&json!({ "edges": [{ "wall": true }, { "cut": 2, "fill": 3 }, null, null], "wallT": 2, "wallLimit": 5, "maxSlope": 0.5 })),
        "ft",
        4,
    )
    .expect("cleaned");
    assert_eq!(
        c,
        json!({ "edges": [{ "wall": true }, { "cut": 2.0, "fill": 3.0 }], "wallT": 2.0, "wallLimit": 5.0, "maxSlope": 0.5, "u": "ft" })
    );
    assert!(sd::clean_sides(Some(&json!({ "edges": [] })), "m", 4).is_none(), "a plain pad is null");
    let s = sd::set_side(Some(&c), &json!("all"), &json!({ "cut": 4 }), 4, "ft").expect("set");
    assert_eq!(
        s["edges"],
        json!([{ "cut": 4.0 }, { "cut": 4.0, "fill": 3.0 }, { "cut": 4.0 }, { "cut": 4.0 }]),
        "all sides get the cut slope and keep their fill"
    );
    let s2 = sd::set_side(Some(&c), &json!(1), &json!({ "wall": true }), 4, "ft").expect("set");
    assert_eq!(s2["edges"], json!([{ "wall": true }, { "wall": true }]), "one side to a wall, the trailing plain sides dropped");
    assert_eq!(sd::set_side(Some(&c), &json!(0), &json!(null), 4, "ft").expect("set")["edges"], json!([null, { "cut": 2.0, "fill": 3.0 }]));
}

#[test]
fn walls_quantities_items_and_solids() {
    let rays = json!([
        { "kind": "wall", "k": 0, "x0": 0, "y0": 0, "x": 1, "y": -1, "z": 100, "z0": 105 },
        { "kind": "wall", "k": 0, "x0": 10, "y0": 0, "x": 10, "y": -1, "z": 101, "z0": 105 },
        { "kind": "cut", "k": 1, "x0": 10, "y0": 10, "x": 11, "y": 10, "z": 102, "z0": 105 }
    ]);
    let w = sd::wall_runs(rays.as_array().map(Vec::as_slice).unwrap_or(&[]));
    assert_eq!(w.len(), 1, "one wall run");
    let run = &w[0];
    assert_eq!(
        run["pts"][0],
        json!({ "x": 0, "y": 0, "ox": 1, "oy": -1, "zPad": 105.0, "zGround": 100.0, "top": 105.0, "bottom": 100.0, "h": 5.0 })
    );
    assert_eq!(run["pts"][1]["h"], json!(4.0));
    assert_eq!(sd::wall_quantities(&w), json!({ "n": 1, "length": 10.0, "faceArea": 45.0, "maxH": 5.0, "avgH": 4.5 }));
    let items = sd::wall_scene_items(&w, "C-GRAD-WALL", 2.0, |h| format!("{h:.1}"));
    assert_eq!(items.len(), 7, "outer face, two ends, two ticks (3 mm at unitPerMm 2: 6 m apart), two height texts");
    assert_eq!(
        items[0],
        json!({ "layer": "C-GRAD-WALL", "kind": "poly", "pts": [{ "x": 1, "y": -1 }, { "x": 10, "y": -1 }], "closed": false })
    );
    assert_eq!(items[4]["kind"], json!("poly"));
    near(items[4]["pts"][0]["x"].as_f64().unwrap_or(0.0), 6.0, 1e-12, "tick x");
    near(items[4]["pts"][0]["y"].as_f64().unwrap_or(0.0), 0.0, 1e-12, "tick y");
    near(items[4]["pts"][1]["x"].as_f64().unwrap_or(0.0), 6.4, 1e-12, "tick outer x");
    near(items[4]["pts"][1]["y"].as_f64().unwrap_or(0.0), -1.0, 1e-12, "tick outer y");
    assert_eq!(items[5]["text"], json!("h 5.0"));
    assert_eq!(items[6]["text"], json!("h 4.0"));
    near(items[5]["x"].as_f64().unwrap_or(0.0), 3.5, 1e-12, "first text x");
    near(items[6]["x"].as_f64().unwrap_or(0.0), 12.0, 1e-12, "last text x");
    assert_eq!(
        serde_json::to_value(sd::wall_solids(&w)).unwrap_or(Value::Null),
        json!([{ "closed": false, "inner": [{ "x": 0, "y": 0 }, { "x": 10, "y": 0 }], "outer": [{ "x": 1, "y": -1 }, { "x": 10, "y": -1 }], "top": [105.0, 105.0], "bottom": [100.0, 101.0] }])
    );
    // a second run joining round the first corner, and walls all round
    let all_round = json!([
        { "kind": "wall", "k": 0, "x0": 0, "y0": 0, "x": 1, "y": -1, "z": 100, "z0": 105 },
        { "kind": "wall", "k": 1, "x0": 0, "y0": 10, "x": 1, "y": 10, "z": 101, "z0": 105 }
    ]);
    let w2 = sd::wall_runs(all_round.as_array().map(Vec::as_slice).unwrap_or(&[]));
    assert_eq!(w2.len(), 1);
    assert_eq!(w2[0]["closed"], json!(true), "walls all round are a closed run");
    assert_eq!(w2[0]["pts"].as_array().map(Vec::len), Some(2));
}

#[test]
fn warnings_for_tall_walls_and_steep_sides() {
    let sides = json!({ "edges": [{ "cut": 0.5 }], "wallT": 1, "wallLimit": 3, "maxSlope": 2, "u": "ft" });
    let pad = json!({ "id": "p1", "name": "Pad", "cut": 1, "fill": 1, "about": { "kind": "pad", "id": "p1" }, "sides": sides });
    let walls = json!([{ "k": [0], "pts": [{ "h": 4.0 }, { "h": 3.5 }] }]);
    let dl =
        json!({ "walls": walls, "rays": [{ "kind": "cut", "k": 0, "d": 5, "dot": 0.0 }, { "kind": "cut", "k": 1, "d": 5, "dot": 0.0 }] });
    let w = sd::side_warnings(&dl, &pad);
    assert_eq!(w.len(), 3, "a tall wall and both sides' slopes steeper than the 2:1 allowed");
    assert_eq!(w[0]["code"], json!("grade.wall.tall"));
    assert_eq!(w[0]["k"], json!([0]));
    assert_eq!(w[0]["h"], json!(4.0));
    assert_eq!(w[0]["limit"], json!(3.0));
    assert_eq!(w[0]["ref"], json!("p1"));
    assert_eq!(w[0]["about"], json!({ "kind": "pad", "id": "p1" }));
    assert_eq!(w[0]["hard"], json!(false));
    assert_eq!(w[0]["severity"], json!("warning"));
    assert!(w[0]["text"].as_str().is_some_and(|t| t.contains("Pad") && t.contains("4.00") && t.contains("3.00")), "{}", w[0]["text"]);
    assert_eq!(w[1]["code"], json!("grade.slope.steep"));
    assert_eq!(w[1]["kind"], json!("cut"));
    assert_eq!(w[1]["H"], json!(0.5), "side 0's own cut slope");
    assert_eq!(w[1]["limit"], json!(2.0));
    assert_eq!(w[1]["k"], json!([0.0]));
    assert!(w[1]["text"].as_str().is_some_and(|t| t.contains("side 1")), "{}", w[1]["text"]);
    // the pad's own cut slope is 1:1, steeper than the 2:1 allowed -> the fallback side (k = 1)
    assert_eq!(w[2]["code"], json!("grade.slope.steep"));
    assert_eq!(w[2]["kind"], json!("cut"));
    assert_eq!(w[2]["H"], json!(1.0));
    assert_eq!(w[2]["limit"], json!(2.0));
    assert_eq!(w[2]["k"], json!([1.0]));
    assert!(w[2]["text"].as_str().is_some_and(|t| t.contains("side 2")), "{}", w[2]["text"]);
    assert!(sd::side_warnings(&dl, &json!({ "id": "p2", "name": "Plain", "cut": 1, "fill": 1 })).is_empty(), "no sides: no warnings");
}

#[allow(dead_code)]
fn _unused(v: &Value) -> bool {
    v.is_null()
}
