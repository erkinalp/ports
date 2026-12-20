//! solar-run.js's project integration (0.8 EG.15): `groundOf` (the graded ground, the existing ground or auto),
//! `siteOf` and `planArray` (the plan over the project's ground, memoised on the ground and the inputs, the region
//! refusal).

use cc_civil::points::Pt;
use cc_civil::project::Project;
use cc_civil::solar::{keep_outs_of, plan_ground, region_of};
use cc_civil::solar_run::{ground_of, plan_array, site_of};
use serde_json::{Value, json};
use std::sync::Arc;

const RAD: f64 = std::f64::consts::PI / 180.0;

fn poly(x0: f64, y0: f64, x1: f64, y1: f64) -> Value {
    json!([{ "x": x0, "y": y0 }, { "x": x1, "y": y0 }, { "x": x1, "y": y1 }, { "x": x0, "y": y1 }])
}

fn grid(dz: f64) -> Vec<Pt> {
    let mut pts: Vec<Pt> = Vec::new();
    let mut n = 1usize;
    let mut x = 0.0;
    while x <= 120.0 {
        let mut y = 0.0;
        while y <= 200.0 {
            pts.push(Pt { n: n.to_string(), x, y, z: Some(100.0 + y * (3.0 * RAD).tan() + dz), d: "GRD".into(), blk: None });
            n += 1;
            y += 10.0;
        }
        x += 10.0;
    }
    pts
}

fn project() -> Project {
    let mut p = Project::new();
    p.set_points(grid(0.0), "t.csv");
    p.change("parcel", &mut |s: &mut Value| {
        s["units"] = json!("m");
        s["parcels"] = json!([{ "id": "r1", "name": "Field", "pts": poly(0.0, 0.0, 120.0, 200.0) }]);
        s["solar"] = json!({ "arrays": [{
            "id": "sa1", "name": "South field", "region": { "kind": "parcel", "ref": "r1" }, "keep": [], "ground": "auto",
            "site": { "lat": 40, "lon": -105, "tz": -7 }, "module": cc_civil::pv::starter_module(),
            "options": { "tilt": 25, "perRow": 12, "stack": 2 }
        }] });
    });
    p
}

fn array_of(p: &Project) -> Value {
    p.state["solar"]["arrays"][0].clone()
}

fn expected_plan(p: &mut Project, a: &Value, use_fg: bool) -> Value {
    let poly = region_of(&p.state, Some(a));
    let keep = keep_outs_of(&p.state, Some(a));
    let surf = if use_fg { p.graded().surface.clone() } else { p.eg().surface.clone().map(Arc::new) }.expect("a surface");
    let mut input = a["options"].clone();
    if let Some(o) = input.as_object_mut() {
        o.insert("polygon".into(), poly);
        o.insert("units".into(), p.state["units"].clone());
        o.insert("site".into(), a["site"].clone());
        o.insert("module".into(), a["module"].clone());
        o.insert("keepOut".into(), Value::Array(keep));
    }
    let f = |x: f64, y: f64| surf.z_at(x, y).unwrap_or(f64::NAN);
    plan_ground(&input, Some(&f))
}

#[test]
fn the_plan_uses_the_project_ground_and_memoises() {
    let mut p = project();
    let a = array_of(&p);
    // siteOf: the array's own place else null
    assert_eq!(site_of(Some(&a)), json!({ "lat": 40, "lon": -105, "tz": -7 }));
    assert_eq!(site_of(Some(&json!({ "site": null }))), Value::Null);
    assert_eq!(site_of(None), Value::Null);
    // groundOf with no grading yet: auto and eg use the existing ground, fg has none
    assert!(ground_of(&mut p, Some(&a)).is_some(), "auto falls back to eg");
    assert!(ground_of(&mut p, Some(&json!({ "ground": "eg" }))).is_some());
    assert!(ground_of(&mut p, Some(&json!({ "ground": "fg" }))).is_none(), "no graded surface yet");
    // the plan over the parcel and the project's existing ground
    let plan = plan_array(&mut p, &a);
    assert_eq!(plan["ok"], json!(true), "{plan}");
    let count = plan["count"].as_f64().unwrap();
    assert!(count > 50.0, "the field fills with tables: {count}");
    assert_eq!(plan["modules"].as_f64(), Some(count * 24.0), "24 modules a table");
    assert_eq!(plan["tilt"].is_null(), true, "no extra keys");
    assert!(plan["tables"][0]["z0"].as_f64().unwrap() > 100.0);
    // exactly planGround over the project's own surface
    let want = expected_plan(&mut p, &a, false);
    assert_eq!(*plan, want, "planArray equals planGround over the existing ground");
    // remembered until the ground or the inputs change
    let plan2 = plan_array(&mut p, &a);
    assert!(Arc::ptr_eq(&plan, &plan2), "the same plan comes back");
    // an input change recomputes
    p.change("solar", &mut |s: &mut Value| {
        s["solar"]["arrays"][0]["options"]["tilt"] = json!(30);
    });
    let a30 = array_of(&p);
    let plan3 = plan_array(&mut p, &a30);
    assert!(!Arc::ptr_eq(&plan3, &plan), "tilt changed the plan");
    assert_eq!(plan3["ok"], json!(true));
    assert_eq!(plan3["options"]["tilt"].as_f64(), Some(30.0));
    assert_eq!(*plan3, expected_plan(&mut p, &a30, false), "the new plan is the new tilt's");
    // a ground change recomputes and lifts every table by the new elevation
    let z0_before = plan3["tables"][0]["z0"].as_f64().unwrap();
    p.set_points(grid(5.0), "t2.csv");
    let plan4 = plan_array(&mut p, &a30);
    assert!(!Arc::ptr_eq(&plan4, &plan3), "the ground moved");
    assert!(plan4["ok"].as_bool() == Some(true));
    let z0_after = plan4["tables"][0]["z0"].as_f64().unwrap();
    assert!((z0_after - z0_before - 5.0).abs() < 1e-6, "5 m higher ground lifts the tables 5 m: {z0_before} -> {z0_after}");
    // a region that resolves to nothing is refused
    let gone = json!({ "id": "sa9", "region": { "kind": "parcel", "ref": "gone" }, "ground": "auto", "site": a["site"], "module": a["module"], "options": {} });
    let g = plan_array(&mut p, &gone);
    assert_eq!(g["ok"], json!(false));
    assert_eq!(g["error"], json!("solar.err.region"));
    assert_eq!(g["tables"], json!([]));
    // an explicit polygon region plans directly
    let poly_a = json!({ "id": "sa2", "region": { "kind": "poly", "pts": poly(0.0, 0.0, 40.0, 60.0) }, "keep": [], "ground": "eg", "site": a["site"], "module": a["module"], "options": a["options"] });
    let pp = plan_array(&mut p, &poly_a);
    assert_eq!(pp["ok"], json!(true), "{pp}");
    assert!(pp["count"].as_f64().unwrap() > 0.0);
    assert_eq!(*pp, expected_plan(&mut p, &poly_a, false), "the polygon region over the existing ground");
}

#[test]
fn the_graded_ground_is_chosen_for_fg_and_auto() {
    let mut p = project();
    // a pad makes the graded surface
    p.change("pad", &mut |s: &mut Value| {
        if let Some(arr) = s["pads"].as_array_mut() {
            arr.push(json!({ "id": "p1", "name": "A", "pts": poly(40.0, 40.0, 80.0, 80.0), "z": 102.0, "cut": 2.0, "fill": 2.0 }));
        }
    });
    let a = array_of(&p);
    assert!(ground_of(&mut p, Some(&a)).is_some(), "auto: the graded surface");
    assert!(ground_of(&mut p, Some(&json!({ "ground": "fg" }))).is_some(), "fg: the graded surface");
    assert!(ground_of(&mut p, Some(&json!({ "ground": "eg" }))).is_some(), "eg: the existing surface");
    // the same polygon over fg and over eg: the graded plan is planGround over the graded surface
    let poly_a = json!({ "id": "sa3", "region": { "kind": "poly", "pts": poly(30.0, 30.0, 90.0, 90.0) }, "keep": [], "ground": "fg", "site": a["site"], "module": a["module"], "options": a["options"] });
    let fg = plan_array(&mut p, &poly_a);
    assert_eq!(fg["ok"], json!(true), "{fg}");
    assert_eq!(*fg, expected_plan(&mut p, &poly_a, true), "fg plans over the graded ground");
    let eg_a = json!({ "id": "sa4", "region": { "kind": "poly", "pts": poly(30.0, 30.0, 90.0, 90.0) }, "keep": [], "ground": "eg", "site": a["site"], "module": a["module"], "options": a["options"] });
    let eg = plan_array(&mut p, &eg_a);
    assert_eq!(eg["ok"], json!(true));
    assert_eq!(*eg, expected_plan(&mut p, &eg_a, false), "eg plans over the existing ground");
    assert_ne!(fg["tables"], eg["tables"], "the pad's graded ground changes the tables");
    // auto without an explicit ground follows the graded surface when there is one
    let auto_a = json!({ "id": "sa5", "region": { "kind": "poly", "pts": poly(30.0, 30.0, 90.0, 90.0) }, "keep": [], "ground": "auto", "site": a["site"], "module": a["module"], "options": a["options"] });
    let auto = plan_array(&mut p, &auto_a);
    assert_eq!(*auto, expected_plan(&mut p, &auto_a, true), "auto uses the graded surface when one exists");
}
