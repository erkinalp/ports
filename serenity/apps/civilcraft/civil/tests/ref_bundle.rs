//! ref-bundle.js: the reference with the source's ground and corridors, the reload, the ground fingerprint, the
//! description and the refusals (the source's ground is built from a real project's TIN).

use cc_civil::points::Pt;
use cc_civil::project::Project;
use cc_civil::ref_bundle::*;
use serde_json::{Value, json};

fn ground_grid(p: &mut Project, z: f64) {
    let mut pts = Vec::new();
    let mut n = 1;
    for x in (0..=100).step_by(50) {
        for y in (0..=100).step_by(50) {
            pts.push(Pt { n: n.to_string(), x: f64::from(x), y: f64::from(y), z: Some(z), d: "G".into(), blk: None });
            n += 1;
        }
    }
    p.set_points(pts, "ground");
}
fn source(z: f64) -> Project {
    let mut p = Project::new();
    ground_grid(&mut p, z);
    p.change("al", &mut |s: &mut Value| {
        s["alignments"] = json!([{ "id": "a1", "name": "Road", "start": 0,
            "pis": [{ "x": 0, "y": 0, "r": 0 }, { "x": 100, "y": 0, "r": 0 }],
            "pvis": [{ "sta": 0, "z": 100, "L": 0 }, { "sta": 100, "z": 100, "L": 0 }] }]);
    });
    p
}

#[test]
fn the_bundle_brings_the_alignment_and_the_ground_and_reloads() {
    let mut src = source(90.0);
    let mut mine = Project::new();
    let r = reference_with_bundle(
        &mut mine,
        &mut src,
        "a1",
        "src.civilcraft",
        &json!({ "ground": true, "corridor": false, "adoptUnits": false, "now": "2026-12-03T10:00:00Z" }),
    );
    let id = r["id"].as_str().expect("the new alignment id").to_string();
    assert_eq!(r["ground"], json!(1), "the source's ground came as one surface");
    assert_eq!(r["unitsAdopted"], Value::Null);
    let a = mine.state["alignments"].as_array().unwrap().iter().find(|x| x["id"] == json!(id)).expect("the copy").clone();
    assert_eq!(a["ref"]["file"], json!("src.civilcraft"));
    assert_eq!(a["ref"]["ground"], json!(true));
    assert_eq!(mine.state["surfaces"].as_array().map(Vec::len), Some(1), "the referenced ground is a surface of this file");
    assert_eq!(mine.state["surfaces"][0]["ref"]["file"], json!("src.civilcraft"));
    let sig = ground_sig(&mine);
    assert!(!sig.is_empty(), "the ground fingerprint");
    let d = describe_ref(&mine, &a, Some(&json!({ "targets": 0, "clips": 0 })));
    assert_eq!(d["file"], json!("src.civilcraft"));
    assert_eq!(d["ground"], json!(true));
    assert_eq!(d["surfaces"].as_array().unwrap().len(), 1);
    assert_eq!(d["surfaces"][0]["role"], json!("ground"));
    assert_eq!(d["notes"]["targets"], json!(0));
    // reload after the source's ground changed: the surface is replaced and the fingerprint moves
    let mut src2 = source(95.0);
    src2.change("prof", &mut |s: &mut Value| {
        s["alignments"][0]["pvis"] = json!([{ "sta": 0, "z": 105, "L": 0 }, { "sta": 100, "z": 105, "L": 0 }]);
    });
    let rr = reload_with_bundle(&mut mine, &id, &mut src2, "src.civilcraft", &json!({ "now": "2026-12-04T00:00:00Z" }));
    assert_eq!(rr["ok"], json!(true), "{rr}");
    assert_eq!(rr["changed"], json!(true), "the alignment copy is refreshed");
    assert_eq!(rr["groundChanged"], json!(true), "the referenced ground's triangles changed");
    assert_eq!(rr["ground"], json!(1));
    assert_eq!(mine.state["surfaces"].as_array().map(Vec::len), Some(1), "the old referenced surface was replaced");
    assert_ne!(ground_sig(&mine), sig, "the new ground fingerprint");
    let a2 = mine.state["alignments"].as_array().unwrap().iter().find(|x| x["id"] == json!(id)).cloned().unwrap();
    assert_eq!(a2["ref"]["at"], json!("2026-12-04T00:00:00Z"));
    // reloading the same source again changes nothing
    let rr2 = reload_with_bundle(&mut mine, &id, &mut src2, "src.civilcraft", &json!({ "now": "2026-12-05T00:00:00Z" }));
    assert_eq!(rr2["ok"], json!(true));
    assert_eq!(rr2["changed"], json!(false));
    assert_eq!(rr2["groundChanged"], json!(false));
}

#[test]
fn the_refusals_the_units_and_a_lost_ground() {
    let mut src = source(90.0);
    let mut mine = Project::new();
    let id =
        reference_with_bundle(&mut mine, &mut src, "a1", "src.civilcraft", &json!({ "ground": true }))["id"].as_str().unwrap().to_string();
    // a source without that alignment
    let mut empty_src = Project::new();
    let miss = reload_with_bundle(&mut mine, &id, &mut empty_src, "src.civilcraft", &json!({ "now": "2026-12-04T00:00:00Z" }));
    assert_eq!(miss["ok"], json!(false));
    assert_eq!(miss["why"], json!("missing"));
    // an alignment that is not a reference
    let notref = reload_with_bundle(&mut mine, "a999", &mut src, "src.civilcraft", &json!({}));
    assert_eq!(notref["ok"], json!(false));
    assert_eq!(notref["why"], json!("notref"));
    assert!(
        reference_with_bundle(&mut mine, &mut src, "a999", "x.civilcraft", &json!({})).is_null(),
        "a source without the alignment brings nothing"
    );
    // an empty file takes the source's units
    src.state["units"] = json!("m");
    let mut fresh = Project::new();
    assert!(empty_file(&fresh));
    let r = reference_with_bundle(
        &mut fresh,
        &mut src,
        "a1",
        "m.civilcraft",
        &json!({ "ground": true, "adoptUnits": true, "now": "2026-12-03T10:00:00Z" }),
    );
    assert_eq!(r["unitsAdopted"], json!("m"));
    assert_eq!(fresh.state["units"], json!("m"), "the empty file adopted the source's units");
    assert!(!empty_file(&fresh), "it is no longer empty");
    // a source that has no ground now: reload drops the ground flag and the referenced surfaces
    let mut src_no_ground = source(90.0);
    src_no_ground.set_points(Vec::new(), "");
    let rr = reload_with_bundle(
        &mut fresh,
        r["id"].as_str().unwrap(),
        &mut src_no_ground,
        "m.civilcraft",
        &json!({ "now": "2026-12-04T00:00:00Z" }),
    );
    assert_eq!(rr["ok"], json!(true), "{rr}");
    assert_eq!(rr["ground"], json!(0));
    assert_eq!(rr["groundChanged"], json!(false));
    let a = fresh.state["alignments"].as_array().unwrap().iter().find(|x| x["id"] == r["id"]).cloned().unwrap();
    assert!(a["ref"].get("ground").is_none(), "the ground flag goes when the source has none");
    assert!(fresh.state.get("surfaces").and_then(Value::as_array).is_none_or(Vec::is_empty), "the old referenced surface is dropped");
}
