//! cc-civil against the values worked by hand in the frozen 0.14.0 test `tests/bin/test-civilcraft-massing.mjs`
//! (massing.js and zoning.js sections), driven through the call-script runner. Fixtures are generated here.

use cc_civil::js::J;
use serde_json::{Value, json};

fn run(calls: Value) -> Vec<Value> {
    let out = cc_civil::script::run(&json!({ "calls": calls }));
    out.as_array().cloned().unwrap_or_default()
}
fn ok(v: &Value) -> &Value {
    assert!(v.get("err").is_none(), "call failed: {v}");
    &v["ok"]
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}
fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn ft(x: f64) -> Value {
    json!({ "x": x, "y": 0.0 })
}
fn box_pts(x: f64, y: f64, w: f64, h: f64) -> Value {
    json!([{ "x": x, "y": y }, { "x": x + w, "y": y }, { "x": x + w, "y": y + h }, { "x": x, "y": y + h }])
}
fn plane_points() -> Value {
    let mut pts = Vec::new();
    let mut n = 1;
    for i in 0..=6 {
        for j in 0..=6 {
            let x = f64::from(i) * 10.0;
            let y = f64::from(j) * 10.0;
            pts.push(json!({ "n": n.to_string(), "x": x, "y": y, "z": 100.0 + 0.1 * x, "d": "G" }));
            n += 1;
        }
    }
    Value::Array(pts)
}

#[test]
fn a_mass_area_gfa_height_levels() {
    let foot = box_pts(10.0, 10.0, 30.0, 40.0);
    let r = run(json!([
        { "op": "mass.cleanMass", "args": [{ "pts": foot, "floors": 3, "floorHeight": 12 }, "ft"] },
    ]));
    let m = ok(&r[0]).clone();
    let r = run(json!([
        { "op": "mass.area", "args": [m] },
        { "op": "mass.gfa", "args": [m] },
        { "op": "mass.height", "args": [m] },
        { "op": "mass.setHeight", "args": [m, 50] },
        { "op": "mass.setHeight", "args": [m, 5] },
        { "op": "mass.setHeight", "args": [m, 0] },
        { "op": "mass.setHeight", "args": [m, 1e9] },
        { "op": "mass.levels", "args": [m, 100] },
    ]));
    near(f(ok(&r[0])), 1200.0, 1e-9, "footprint 30 × 40");
    near(f(ok(&r[1])), 3600.0, 1e-9, "three floors");
    near(f(ok(&r[2])), 36.0, 1e-12, "3 × 12");
    nears(&[f(ok(&r[3])), f(ok(&r[4])), f(ok(&r[5])), f(ok(&r[6]))], &[4.0, 1.0, 1.0, 200.0], "push/pull floors");
    let lv = ok(&r[7]);
    near(f(&lv[2]["z"]), 124.0, 1e-12, "level 3 starts at 100 + 2 × 12");
    near(f(&lv[2]["top"]), 136.0, 1e-12, "and tops at 136");
    // clockwise outlines have the same area
    let cw: Vec<Value> = foot.as_array().cloned().unwrap_or_default().into_iter().rev().collect();
    let r = run(json!([{ "op": "mass.cleanMass", "args": [{ "pts": cw, "floors": 3 }, "ft"] }]));
    let r = run(json!([{ "op": "mass.area", "args": [ok(&r[0])] }]));
    near(f(ok(&r[0])), 1200.0, 1e-9, "clockwise area");
}
fn nears(got: &[f64], want: &[f64], what: &str) {
    for (a, b) in got.iter().zip(want) {
        assert!((a - b).abs() <= 1e-9, "{what}: {a} vs {b}");
    }
}

#[test]
fn ground_under_a_mass_and_the_three_bases() {
    let pts = plane_points();
    let foot = box_pts(10.0, 10.0, 30.0, 40.0);
    let mk = |base: &str| json!({ "pts": foot, "floors": 3, "floorHeight": 12, "base": base });
    let r = run(json!([
        { "op": "tin.buildSurface", "args": [{ "points": pts }], "as": "S" },
        { "op": "mass.cleanMass", "args": [mk("stepped"), "ft"] },
        { "op": "mass.cleanMass", "args": [mk("podium"), "ft"] },
        { "op": "mass.cleanMass", "args": [mk("cut"), "ft"] },
        { "op": "mass.groundUnder", "args": [mk("stepped"), "S"] },
        { "op": "mass.measure", "args": [mk("podium"), "S"] },
        { "op": "mass.measure", "args": [mk("cut"), "S"] },
        { "op": "mass.measure", "args": [mk("stepped"), "S"] },
    ]));
    let g = ok(&r[4]);
    near(f(&g["min"]), 101.0, 0.02, "lowest ground 101");
    near(f(&g["max"]), 104.0, 0.02, "highest 104");
    near(f(&g["mean"]), 102.5, 0.01, "average 102.5");
    assert_eq!(g["missing"], json!(0), "every spot on the surface");
    let pod = ok(&r[5]);
    near(f(&pod["z0"]), 104.0, 1e-12, "podium: high side");
    near(f(&pod["fill"]), 1800.0, 2.0, "podium fill 1,800");
    near(f(&pod["cut"]), 0.0, 2.0, "podium cut 0");
    let cut = ok(&r[6]);
    near(f(&cut["z0"]), 101.0, 1e-12, "cut: low side");
    near(f(&cut["cut"]), 1800.0, 2.0, "cut 1,800");
    near(f(&cut["fill"]), 0.0, 2.0, "cut fill 0");
    let st = ok(&r[7]);
    near(f(&st["z0"]), 102.5, 0.01, "stepped: average");
    near(f(&st["fill"]), 450.0, 2.0, "stepped fill 450");
    near(f(&st["cut"]), 450.0, 2.0, "stepped cut 450");
    // half off the surface, wholly off it
    let r = run(json!([
        { "op": "tin.buildSurface", "args": [{ "points": pts }], "as": "S" },
        { "op": "mass.cleanMass", "args": [{ "pts": box_pts(50.0, 10.0, 30.0, 40.0) }, "ft"] },
        { "op": "mass.groundUnder", "args": [{ "pts": box_pts(50.0, 10.0, 30.0, 40.0) }, "S"] },
        { "op": "mass.groundUnder", "args": [{ "pts": box_pts(500.0, 500.0, 10.0, 10.0) }, "S"] },
    ]));
    let off = ok(&r[2]);
    assert!(off["missing"].as_u64().unwrap_or(0) > 0 && off["n"].as_u64().unwrap_or(0) > 0, "half off: spots missing counted");
    assert!(ok(&r[3]).is_null(), "wholly off the surface: no ground");
}

#[test]
fn triangulate_and_mesh() {
    let l = json!([{ "x": 0, "y": 0 }, { "x": 40, "y": 0 }, { "x": 40, "y": 10 }, { "x": 10, "y": 10 }, { "x": 10, "y": 30 }, { "x": 0, "y": 30 }]);
    let r = run(json!([
        { "op": "mass.triangulate", "args": [l] },
        { "op": "mass.cleanMass", "args": [{ "pts": l, "floors": 2, "floorHeight": 10 }, "ft"] },
        { "op": "mass.mesh", "args": [{ "pts": l, "floors": 2, "floorHeight": 10 }, 100, 95] },
    ]));
    let tri = ok(&r[0]).as_array().cloned().unwrap_or_default();
    assert_eq!(tri.len(), 12, "an L-shape: four triangles");
    let mut area = 0.0;
    let pts = l.as_array().cloned().unwrap_or_default();
    for k in (0..tri.len()).step_by(3) {
        let a = pts.get(tri[k].as_u64().unwrap_or(0) as usize).cloned().unwrap_or(Value::Null);
        let b = pts.get(tri[k + 1].as_u64().unwrap_or(0) as usize).cloned().unwrap_or(Value::Null);
        let c = pts.get(tri[k + 2].as_u64().unwrap_or(0) as usize).cloned().unwrap_or(Value::Null);
        let (ax, ay) = (f(&a["x"]), f(&a["y"]));
        let (bx, by) = (f(&b["x"]), f(&b["y"]));
        let (cx, cy) = (f(&c["x"]), f(&c["y"]));
        area += ((bx - ax) * (cy - ay) - (by - ay) * (cx - ax)).abs() / 2.0;
    }
    near(area, 600.0, 1e-9, "areas add up to the L");
    let mesh = ok(&r[2]);
    let pos: Vec<f64> = mesh["positions"].as_array().cloned().unwrap_or_default().iter().map(f).collect();
    let idx: Vec<usize> =
        mesh["indices"].as_array().cloned().unwrap_or_default().iter().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
    let nor: Vec<f64> = mesh["normals"].as_array().cloned().unwrap_or_default().iter().map(f).collect();
    assert!(nor.iter().all(|v| v.is_finite()), "normals finite");
    let mut wall = 0.0;
    let mut roof = 0.0;
    for k in (0..idx.len()).step_by(3) {
        let p = |i: usize| -> [f64; 3] {
            let v = idx[i];
            [pos[3 * v], pos[3 * v + 1], pos[3 * v + 2]]
        };
        let (a, b, c) = (p(k), p(k + 1), p(k + 2));
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let cr = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
        let ar = (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt() / 2.0;
        if cr[2].abs() > 1e-9 {
            roof += ar;
        } else {
            wall += ar;
        }
    }
    near(roof, 600.0, 1e-3, "roof is 600");
    near(wall, 140.0 * 25.0, 1e-2, "walls: perimeter 140 × 25");
}

#[test]
fn untrusted_masses_and_the_project_file() {
    let r = run(json!([
        { "op": "mass.cleanMass", "args": [{ "id": "m7", "name": "A\u{7}B", "floors": 9999, "floorHeight": -3, "base": "x",
            "ground": "fg", "parcel": "r2", "pts": [{ "x": 0, "y": 0 }, { "x": "x", "y": 1 }, { "x": 10, "y": 0 }, { "x": 10, "y": 10 }] }, "m"] },
        { "op": "mass.cleanMass", "args": [{ "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }] }, "ft"] },
        { "op": "mass.cleanMass", "args": [{ "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }, { "x": 2, "y": 2 }] }, "ft"] },
        { "op": "mass.cleanMass", "args": [null, "ft"] },
    ]));
    let c = ok(&r[0]);
    assert_eq!(c["name"], json!("A B"));
    assert_eq!(c["pts"].as_array().map(|a| a.len()), Some(3));
    assert_eq!(f(&c["floors"]), 200.0);
    assert_eq!(c["floorHeight"], json!(3.6));
    assert_eq!(c["base"], json!("stepped"));
    assert_eq!(c["ground"], json!("fg"));
    assert_eq!(c["parcel"], json!("r2"));
    assert!(ok(&r[1]).is_null() && ok(&r[2]).is_null() && ok(&r[3]).is_null(), "bad footprints refused");
    // the project file keeps masses and zoning
    let mut p = cc_civil::project::Project::new();
    let foot = box_pts(10.0, 10.0, 30.0, 40.0);
    let cm = cc_civil::massing::clean_mass(
        &json!({ "pts": foot, "floors": 4, "floorHeight": 11, "base": "podium", "use": "Housing", "id": "m1", "name": "Block A" }),
        "ft",
    )
    .expect("a clean mass");
    let m = json!({ "id": "m1", "name": cm.name, "pts": foot, "floors": 4, "floorHeight": 11, "base": "podium", "ground": "eg", "use": "Housing", "parcel": null });
    let p = &mut p;
    p.change("Mass", &mut |s: &mut Value| {
        if let Some(a) = s.get_mut("masses").and_then(Value::as_array_mut) {
            a.push(m.clone());
        }
    });
    let q = cc_civil::project::Project::from_json(&p.to_json()).map(|(q, _)| q).ok();
    let mut q = q.expect("reload");
    assert_eq!(
        cc_civil::project::js_stringify(&q.state["masses"]),
        cc_civil::project::js_stringify(&json!([m.clone()])),
        "project file keeps masses"
    );
    assert_ne!(q.next_id("m"), "m1", "new ids do not reuse a saved mass's");
    assert!(cc_civil::project::Project::new().to_json().get("masses").is_none(), "no masses, no key");
    assert!(p.undo().is_some(), "drawing a mass is one undo step");
    assert_eq!(p.state["masses"].as_array().map(|a| a.len()), Some(0));
    // plan items
    let r = run(json!([
        { "op": "mass.planItems", "args": [{ "pts": foot, "floors": 4, "floorHeight": 11, "name": "Block A" }, { "units": "ft", "unitPerMm": 1 }] },
    ]));
    let items = ok(&r[0]).as_array().cloned().unwrap_or_default();
    assert_eq!(items[0]["layer"], json!("A-MASS"));
    assert_eq!(items[0]["closed"], json!(true));
    assert_eq!(items[1]["text"], json!("Block A"));
    let t2 = items[2]["text"].as_str().unwrap_or("").to_string();
    assert!(t2.contains("4 floors") && t2.contains("4,800"), "plan label: {t2}");
    // zoning in the file
    let zone = json!({ "parcel": "r1", "front": 25, "side": 10, "rear": 20, "heightCap": 40, "sky": { "h0": 20, "rise": 2, "from": "front" }, "far": 0.9, "coverage": 0.45 });
    let mut p2 = cc_civil::project::Project::new();
    p2.change("Zone", &mut |st: &mut Value| {
        if let Some(a) = st.get_mut("zoning").and_then(Value::as_array_mut) {
            a.push(zone.clone());
        }
    });
    let q2 = cc_civil::project::Project::from_json(&p2.to_json()).map(|(q, _)| q).expect("reload zoning");
    let cz = cc_civil::zoning::clean_zone(&zone, "ft").expect("clean zone");
    assert_eq!(
        cc_civil::project::js_stringify(&q2.state["zoning"]),
        cc_civil::project::js_stringify(&json!([cz.j()])),
        "project file keeps zoning limits"
    );
    assert!(cc_civil::project::Project::new().to_json().get("zoning").is_none(), "no zoning, no key");
}

#[test]
fn zoning_setbacks_envelope_concave_and_circle() {
    let lot = json!([{ "x": 0, "y": 0 }, { "x": 100, "y": 0 }, { "x": 100, "y": 200 }, { "x": 0, "y": 200 }]);
    let parcel = json!({ "pts": lot });
    let r = run(json!([
        { "op": "zone.cleanZone", "args": [{ "parcel": "r1", "front": 25, "side": 10, "rear": 20, "frontCourse": 0 }, "ft"] },
        { "op": "zone.courseSetbacks", "args": [parcel, { "parcel": "r1", "front": 25, "side": 10, "rear": 20, "frontCourse": 0 }] },
        { "op": "zone.envelope", "args": [parcel, { "parcel": "r1", "front": 25, "side": 10, "rear": 20, "frontCourse": 0 }] },
        { "op": "zone.envelope", "args": [parcel, { "parcel": "r1" }] },
        { "op": "zone.envelope", "args": [parcel, { "parcel": "r1", "front": 25, "side": 10, "rear": 20, "setbacks": { "1": 30 } }] },
        { "op": "zone.envelope", "args": [parcel, { "parcel": "r1", "front": 10, "side": 10, "rear": 10 }] },
        { "op": "zone.mitreInset", "args": [[{ "x": 0, "y": 0 }, { "x": 100, "y": 0 }, { "x": 100, "y": 200 }, { "x": 0, "y": 200 }], [10, 10, 10, 10]] },
        { "op": "zone.envelope", "args": [{ "pts": [{ "x": 0, "y": 0 }, { "x": 20, "y": 0 }, { "x": 20, "y": 100 }, { "x": 0, "y": 100 }] }, { "parcel": "r1", "front": 5, "side": 12, "rear": 5 }] },
    ]));
    assert_eq!(ok(&r[1]), &json!([25.0, 10.0, 20.0, 10.0]), "front 25, side 10, rear 20, side 10");
    let env = ok(&r[2]);
    near(f(&env["area"]), 80.0 * 155.0, 1e-6, "rectangle lot envelope");
    near(f(&env["lotArea"]), 20000.0, 1e-9, "lot 20,000");
    let poly = env["poly"].as_array().cloned().unwrap_or_default();
    let xs: Vec<f64> = poly.iter().map(|q| f(&q["x"])).collect();
    let ys: Vec<f64> = poly.iter().map(|q| f(&q["y"])).collect();
    assert_eq!(xs.iter().cloned().fold(f64::INFINITY, f64::min), 10.0);
    assert_eq!(xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max), 90.0);
    assert_eq!(ys.iter().cloned().fold(f64::INFINITY, f64::min), 25.0);
    assert_eq!(ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max), 180.0);
    assert!(ok(&r[3])["problem"].is_null());
    near(f(&ok(&r[3])["area"]), 20000.0, 1e-9, "no limits: whole lot");
    near(f(&ok(&r[4])["area"]), 60.0 * 155.0, 1e-6, "typed east side 30 wins");
    let uni = ok(&r[5]);
    assert_eq!(uni["uniform"], json!(true));
    let mi = ok(&r[6]);
    let mp = mi["poly"].as_array().cloned().unwrap_or_default();
    assert_eq!(mp.len(), 4, "mitre inset gives 4 corners");
    // mitre polygon agrees with the uniform offset feature
    let fl = cc_civil::featureline::offset_feature(
        &cc_civil::featureline::Feature {
            id: None,
            name: String::new(),
            pts: vec![
                cc_civil::geo::P3 { x: 0.0, y: 0.0, z: 0.0 },
                cc_civil::geo::P3 { x: 100.0, y: 0.0, z: 0.0 },
                cc_civil::geo::P3 { x: 100.0, y: 200.0, z: 0.0 },
                cc_civil::geo::P3 { x: 0.0, y: 200.0, z: 0.0 },
            ],
            bulges: Vec::new(),
            closed: true,
            use_: "eg".into(),
            daylight: false,
            cut: 2.0,
            fill: 2.0,
            tag: None,
            construction: false,
            stroke: None,
        },
        -10.0,
        None,
        None,
    )
    .0;
    if let Some(fe) = fl {
        let up = uni["poly"].as_array().cloned().unwrap_or_default();
        for (k, q) in up.iter().enumerate() {
            let p = fe.pts.get(k).copied().unwrap_or_default();
            assert!((f(&q["x"]) - p.x).abs() < 1e-9 && (f(&q["y"]) - p.y).abs() < 1e-9, "uniform offset matches featureline");
        }
    }
    let thin = ok(&r[7]);
    assert!(thin["poly"].is_null() && !thin["problem"].is_null() && f(&thin["area"]) == 0.0, "folded envelope with a reason");
    // a clockwise lot gives an envelope too
    let cw = json!([{ "x": 0, "y": 200 }, { "x": 100, "y": 200 }, { "x": 100, "y": 0 }, { "x": 0, "y": 0 }]);
    let r = run(
        json!([{ "op": "zone.envelope", "args": [{ "pts": cw }, { "parcel": "r1", "front": 25, "side": 10, "rear": 20, "frontCourse": 0 }] }]),
    );
    assert!(ok(&r[0])["poly"].is_array() && f(&ok(&r[0])["area"]) > 0.0, "clockwise lot envelope");

    // a concave L: 100 × 40 plus 40 × 60; taken in 5 ft: 4,500
    let l = json!({ "pts": [{ "x": 0, "y": 0 }, { "x": 100, "y": 0 }, { "x": 100, "y": 40 }, { "x": 40, "y": 40 }, { "x": 40, "y": 100 }, { "x": 0, "y": 100 }] });
    let r = run(json!([
        { "op": "zone.envelope", "args": [l, { "parcel": "r2", "front": 5, "side": 5, "rear": 5 }] },
        { "op": "zone.envelope", "args": [l, { "parcel": "r2", "front": 10, "side": 5, "rear": 5, "frontCourse": 0 }] },
        { "op": "zone.insideArea", "args": [[{ "x": 5, "y": 5 }, { "x": 95, "y": 5 }, { "x": 95, "y": 35 }, { "x": 35, "y": 35 }, { "x": 35, "y": 95 }, { "x": 5, "y": 95 }], box_pts(10.0, 10.0, 30.0, 20.0)] },
    ]));
    near(f(&ok(&r[0])["area"]), 4500.0, 1e-6, "L taken in 5 ft: 4,500");
    let lp = ok(&r[0])["poly"].as_array().cloned().unwrap_or_default();
    assert!(lp.iter().any(|q| (f(&q["x"]) - 35.0).abs() < 1e-9 && (f(&q["y"]) - 35.0).abs() < 1e-9), "reflex corner moves to (35, 35)");
    near(f(&ok(&r[1])["area"]), 90.0 * 25.0 + 30.0 * 60.0, 1e-6, "street line 10, rest 5: 4,050");
    near(f(ok(&r[2])), 600.0, 1e-6, "a 30 × 20 mass at (10, 10) is wholly inside");
    // over the inner corner: 100 + 75 = 175 inside
    let r = run(json!([
        { "op": "zone.insideArea", "args": [[{ "x": 5, "y": 5 }, { "x": 95, "y": 5 }, { "x": 95, "y": 35 }, { "x": 35, "y": 35 }, { "x": 35, "y": 95 }, { "x": 5, "y": 95 }], box_pts(30.0, 30.0, 20.0, 20.0)] },
        { "op": "zone.checkMasses", "args": [l, { "parcel": "r2", "front": 5, "side": 5, "rear": 5 }, [{ "pts": box_pts(30.0, 30.0, 20.0, 20.0), "floors": 2, "floorHeight": 12, "id": "m1" }]] },
    ]));
    near(f(ok(&r[0])), 175.0, 1e-6, "over the inner corner: 175 inside");
    let cm = ok(&r[1]);
    near(f(&cm["items"][0]["value"]), 225.0, 1e-6, "setback: 225 outside");
    assert_eq!(cm["ok"], json!(false), "and the lot does not comply");
    // a round lot (two arcs) taken in 5 ft: about π × 45²
    let round = json!({ "pts": [{ "x": 0, "y": 0, "b": 1 }, { "x": 100, "y": 0, "b": 1 }] });
    let r = run(json!([{ "op": "zone.envelope", "args": [round, { "parcel": "r3", "front": 5, "side": 5, "rear": 5 }] }]));
    let want = std::f64::consts::PI * 45.0 * 45.0;
    near(f(&ok(&r[0])["area"]), want, want * 0.01, "round lot taken in 5 ft");
}

#[test]
fn zoning_height_sky_far_coverage_and_untrusted() {
    let lot = json!({ "pts": [{ "x": 0, "y": 0 }, { "x": 100, "y": 0 }, { "x": 100, "y": 200 }, { "x": 0, "y": 200 }] });
    let z = json!({ "parcel": "r1", "front": 25, "side": 10, "rear": 20, "heightCap": 40, "sky": { "h0": 20, "rise": 2, "from": "front" }, "far": 0.9, "coverage": 0.45 });
    let boxm = |x: f64, y: f64, w: f64, h: f64, fl: f64| json!({ "pts": box_pts(x, y, w, h), "floors": fl, "floorHeight": 12 });
    let r = run(json!([
        { "op": "zone.allowedHeight", "args": [lot, z, box_pts(20.0, 10.0, 30.0, 30.0)] },
        { "op": "zone.allowedHeight", "args": [lot, z, box_pts(20.0, 5.0, 30.0, 30.0)] },
        { "op": "zone.allowedHeight", "args": [lot, z, box_pts(20.0, 30.0, 30.0, 30.0)] },
        { "op": "zone.checkMasses", "args": [lot, z, [boxm(20.0, 30.0, 30.0, 30.0, 3.0)]] },
        { "op": "zone.checkMasses", "args": [lot, { "parcel": "r1", "heightCap": 40, "sky": { "h0": 20, "rise": 2, "from": "front" } }, [boxm(20.0, 5.0, 30.0, 30.0, 3.0)]] },
        { "op": "zone.allowedHeight", "args": [lot, { "parcel": "r1", "sky": { "h0": 20, "rise": 2, "from": "all" } }, box_pts(95.0, 100.0, 5.0, 10.0)] },
        { "op": "zone.checkMasses", "args": [lot, z, [boxm(20.0, 30.0, 30.0, 40.0, 3.0)]] },
        { "op": "zone.checkMasses", "args": [lot, z, [boxm(15.0, 30.0, 70.0, 120.0, 4.0)]] },
        { "op": "zone.checkMasses", "args": [lot, z, [boxm(15.0, 30.0, 30.0, 40.0, 3.0), boxm(55.0, 30.0, 30.0, 40.0, 3.0)]] },
        { "op": "zone.cleanZone", "args": [{ "parcel": "r9", "front": -4, "side": "x", "rear": 1e9, "heightCap": 5, "sky": { "h0": 3, "rise": 0 }, "coverage": 2, "setbacks": { "0": 4, "a": 1, "3": -2 } }, "ft"] },
        { "op": "zone.cleanZone", "args": [{ "parcel": "x" }] },
        { "op": "zone.cleanZone", "args": [null] },
    ]));
    near(f(&ok(&r[0])["height"]), 40.0, 1e-9, "corner 10 ft in: plane 40, cap 40");
    near(f(&ok(&r[1])["height"]), 30.0, 1e-9, "corner 5 ft in: plane 30");
    assert_eq!(ok(&r[1])["by"], json!("sky"), "by the sky plane");
    near(f(&ok(&r[2])["height"]), 40.0, 1e-9, "corner 30 ft in: cap 40");
    assert_eq!(ok(&r[2])["by"], json!("cap"));
    let r1 = ok(&r[3]);
    assert_eq!(
        r1["items"].as_array().and_then(|a| a.iter().find(|i| i["key"] == json!("height"))).map(|i| i["ok"].clone()),
        Some(json!(true)),
        "36 ft at 30 ft in: under the cap"
    );
    let h2 =
        ok(&r[4])["items"].as_array().cloned().unwrap_or_default().into_iter().find(|i| i["key"] == json!("height")).unwrap_or(Value::Null);
    assert_eq!(h2["ok"], json!(false), "36 ft with a corner 5 ft from the street: over the plane");
    near(f(&h2["limit"]), 30.0, 1e-9, "limit 30");
    assert_eq!(h2["value"], json!(36.0), "value 36");
    near(f(&ok(&r[5])["height"]), 20.0, 1e-9, "from every line: corner on the east line limited to h0");
    let ok1 = ok(&r[6]);
    near(f(&ok1["coverage"]), 0.06, 1e-12, "coverage 0.06");
    near(f(&ok1["far"]), 0.18, 1e-12, "FAR 0.18");
    assert_eq!(ok1["ok"], json!(true), "under 0.9 and 0.45: complies");
    let big = ok(&r[7]);
    near(f(&big["coverage"]), 0.42, 1e-12, "coverage 0.42");
    near(f(&big["far"]), 1.68, 1e-12, "FAR 1.68");
    assert_eq!(
        big["items"].as_array().and_then(|a| a.iter().find(|i| i["key"] == json!("far"))).map(|i| i["ok"].clone()),
        Some(json!(false)),
        "FAR breaks 0.9"
    );
    assert_eq!(
        big["items"].as_array().and_then(|a| a.iter().find(|i| i["key"] == json!("coverage"))).map(|i| i["ok"].clone()),
        Some(json!(true)),
        "coverage 0.42 within 0.45"
    );
    near(f(&ok(&r[8])["coverage"]), 2400.0 / 20000.0, 1e-12, "two masses add up: coverage 0.12");
    let c0 = ok(&r[9]);
    assert_eq!(f(&c0["front"]), 0.0);
    assert_eq!(f(&c0["side"]), 0.0);
    assert_eq!(f(&c0["rear"]), 0.0);
    assert!(c0["sky"].is_null());
    assert_eq!(f(&c0["coverage"]), 0.0);
    assert_eq!(cc_civil::project::js_stringify(&c0["setbacks"]), "{\"0\":4}", "untrusted zoning: negatives, text, huge numbers dropped");
    assert!(ok(&r[10]).is_null() && ok(&r[11]).is_null(), "a zone needs a parcel id");
    // silence the unused helper warning from ft
    let _ = ft(0.0);
}
