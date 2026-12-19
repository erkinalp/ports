//! The pure parts of `sides-ui.js` (the pad's Sides and retaining walls block): the mode of each side, the patches a
//! mode change makes, the slope input, the envelope numbers, the quantities and warnings; plus the 3D wall solids and
//! the plan's wall layer items from `sides.js`.

use cc_civil::points::Pt;
use cc_civil::project::Project;
use cc_civil::sides as sd;
use cc_civil::sides_ui as su;
use cc_civil::site3d;
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!(a.is_finite() && b.is_finite() && (a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}

#[test]
fn the_slope_box_takes_the_four_forms() {
    assert_eq!(su::slope_input("3", false), su::SlopeInput::H(3.0));
    assert_eq!(su::slope_input("3:1", false), su::SlopeInput::H(3.0));
    assert!(matches!(su::slope_input("33%", false), su::SlopeInput::H(h) if (h - 3.0303030303030303).abs() < 1e-12));
    assert!(matches!(su::slope_input("18.4°", false), su::SlopeInput::H(h) if (h - 3.006110903495367).abs() < 1e-12));
    assert_eq!(su::slope_input("vertical", false), su::SlopeInput::Invalid, "a vertical side is a wall, not a slope");
    assert_eq!(su::slope_input("abc", false), su::SlopeInput::Invalid);
    assert_eq!(su::slope_input("", false), su::SlopeInput::Invalid, "a slope must be typed");
    assert_eq!(su::slope_input("", true), su::SlopeInput::Blank, "the steepest slope allows a blank (none)");
    assert_eq!(su::slope_input("100", false), su::SlopeInput::H(100.0), "up to 100:1");
    assert_eq!(su::slope_input("101", false), su::SlopeInput::Invalid, "above 100:1 is refused");
}

#[test]
fn modes_patches_and_the_block_state() {
    assert_eq!(su::edge_mode(Some(&json!({ "wall": true }))), "wall");
    assert_eq!(su::edge_mode(Some(&json!({ "cut": 2, "fill": 3 }))), "own");
    assert_eq!(su::edge_mode(Some(&json!(null))), "pad");
    assert_eq!(su::edge_mode(None), "pad");
    let e = json!({ "cut": 2.5, "fill": 4.0 });
    assert_eq!(su::mode_patch("wall", Some(&e), 2.0, 3.0), json!({ "wall": true }));
    assert_eq!(su::mode_patch("pad", Some(&e), 2.0, 3.0), Value::Null);
    assert_eq!(su::mode_patch("own", Some(&e), 2.0, 3.0), json!({ "cut": 2.5, "fill": 4.0 }), "its own slopes when it has them");
    assert_eq!(su::mode_patch("own", Some(&json!({ "wall": true })), 2.0, 3.0), json!({ "cut": 2.0, "fill": 3.0 }), "else the pad's");
    assert_eq!(su::all_patch("wall"), json!({ "wall": true }));
    assert_eq!(su::all_patch("slope"), Value::Null);
    let sides = json!({ "edges": [{ "wall": true }, { "cut": 2, "fill": 3 }], "wallT": 1.5, "wallLimit": 4, "maxSlope": 2 });
    let b = su::block(Some(&sides), "ft", 3, 2.0, 3.0, None);
    assert_eq!(b.modes, vec!["wall", "own", "pad"]);
    assert_eq!(b.all_mode, "mixed", "not every side is a wall, not every side the pad's slopes");
    near(b.wall_t, 1.5, 1e-12, "wallT from the sides");
    near(b.wall_limit, 4.0, 1e-12, "wallLimit from the sides");
    assert_eq!(b.max_slope, Some(2.0), "the steepest slope");
    let walls = json!([{ "k": [0], "pts": [{ "h": 4.0 }, { "h": 3.0 }] }]);
    let info = json!({
        "walls": walls,
        "warnings": [{ "code": "grade.wall.tall", "text": "Pad: a retaining wall 4.00 ft high" }, { "code": "x" }]
    });
    let b = su::block(Some(&sides), "ft", 3, 2.0, 3.0, Some(&info));
    near(b.q.get("n").and_then(Value::as_f64).unwrap_or(0.0), 1.0, 0.0, "one wall run");
    assert_eq!(b.warnings, vec!["Pad: a retaining wall 4.00 ft high".to_string()], "the warnings' texts");
    let all_walls = json!({ "edges": [{ "wall": true }, { "wall": true }] });
    assert_eq!(su::block(Some(&all_walls), "ft", 2, 2.0, 3.0, None).all_mode, "wall");
    let all_pad = json!({ "edges": [null, null] });
    assert_eq!(su::block(Some(&all_pad), "ft", 2, 2.0, 3.0, None).all_mode, "slope");
    let b2 = su::block(None, "m", 2, 2.0, 3.0, None);
    near(b2.wall_t, 0.3, 1e-12, "metric default wallT");
    near(b2.wall_limit, 1.0, 1e-12, "metric default wallLimit");
    assert_eq!(b2.max_slope, None);
    let cc = su::clean_copy(Some(&sides), "ft", 3);
    assert_eq!(cc["edges"], json!([{ "wall": true }, { "cut": 2, "fill": 3 }]));
    assert_eq!(cc["wallT"].as_f64(), Some(1.5));
    assert_eq!(cc["maxSlope"].as_f64(), Some(2.0));
    let qt = su::quantities_text(&json!({ "n": 1, "length": 10.0, "faceArea": 45.0, "maxH": 5.0, "avgH": 4.5 }), "ft");
    assert_eq!(
        qt,
        vec![
            ("sides.q.length".to_string(), "10.00 ft".to_string()),
            ("sides.q.face".to_string(), "45.00 ft²".to_string()),
            ("sides.q.maxh".to_string(), "5.00 ft".to_string()),
            ("sides.q.avgh".to_string(), "4.50 ft".to_string())
        ]
    );
    assert!(su::quantities_text(&json!({ "n": 0 }), "ft").is_empty(), "no walls: no quantities");
}

#[test]
fn changing_one_envelope_number_and_the_walls_in_3d() {
    // sides.js set_prop: the block's wall thickness, limit and steepest slope, cleaned as stored
    let s = sd::set_prop(None, "wallT", &json!(2.0), 4, "ft").expect("set");
    assert_eq!(s["wallT"], json!(2.0));
    assert_eq!(s["wallLimit"], json!(3.3), "the default kept");
    let s = sd::set_prop(Some(&s), "wallLimit", &json!(5.0), 4, "ft").expect("set");
    assert_eq!(s["wallLimit"], json!(5.0));
    assert_eq!(sd::set_prop(Some(&s), "wallT", &json!(-1.0), 4, "ft"), None, "a negative thickness is refused");
    assert_eq!(sd::set_prop(Some(&s), "wallLimit", &json!(0.0), 4, "ft"), None, "a zero limit is refused");
    let s = sd::set_prop(Some(&s), "maxSlope", &json!(0.5), 4, "ft").expect("set");
    assert_eq!(s["maxSlope"], json!(0.5));
    assert_eq!(sd::set_prop(Some(&s), "maxSlope", &json!(0.0), 4, "ft"), None, "zero is not a slope");
    let cleared = sd::set_prop(Some(&s), "maxSlope", &Value::Null, 4, "ft").expect("still set by wallT/wallLimit");
    assert!(cleared.get("maxSlope").is_none_or(Value::is_null), "maxSlope cleared");
    let only = sd::set_prop(None, "maxSlope", &json!(0.5), 4, "ft").expect("set");
    assert!(sd::set_prop(Some(&only), "maxSlope", &Value::Null, 4, "ft").is_none(), "back to the defaults: a plain pad");

    // a walled pad in the 3D site scene: the walls are solids (sides.js wallSolids in site3d.rs)
    let mut p = Project::new();
    let mut pts: Vec<Pt> = Vec::new();
    let mut n = 1usize;
    let mut x = 0.0;
    while x <= 200.0 {
        let mut y = 0.0;
        while y <= 160.0 {
            pts.push(Pt { n: n.to_string(), x, y, z: Some(100.0), d: "G".into(), blk: None });
            n += 1;
            y += 10.0;
        }
        x += 10.0;
    }
    p.set_points(pts, "ground");
    let sides = sd::set_side(None, &json!("all"), &json!({ "wall": true }), 4, "ft").expect("sides");
    p.change("pad", &mut |st: &mut Value| {
        if let Some(a) = st["pads"].as_array_mut() {
            a.push(json!({ "id": "p1", "name": "Pad", "pts": [{ "x": 40, "y": 40 }, { "x": 80, "y": 40 }, { "x": 80, "y": 80 }, { "x": 40, "y": 80 }], "z": 102.0, "cut": 2.0, "fill": 2.0, "sides": sides }));
        }
    });
    let g = p.graded();
    let walls = g.items.first().and_then(|i| i.info.get("walls")).and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(!walls.is_empty(), "the walled pad grades its walls");
    let solids = sd::wall_solids(&walls);
    assert!(!solids.is_empty(), "wall solids come out");
    let input = site3d::site_input(&mut p);
    assert!(input.pads.iter().all(|q| !q.walls.is_empty()), "the site input carries the pad's wall solids");
    drop(input);
    let input = site3d::site_input(&mut p);
    let sc = site3d::build_site3d(&input, &site3d::Opts::default());
    let wm = sc.meshes.iter().find(|m| m.key == "walls").expect("a walls mesh in the 3D scene");
    assert!(wm.positions.len() > 30 && !wm.indices.is_empty(), "the solids have triangles ({} vertices)", wm.positions.len() / 3);
    assert!(wm.owners.as_ref().is_some_and(|o| o.iter().any(|o| o.kind == "pad")), "owned by the pad");
}
