//! ifc-civil-model.js (0.16.0) against the 0.16.0 JS module run under Node
//! (`fixtures/ifc_civil_model/oracle.json` holds the oracle's output for `scenario.json`): the IFC export model
//! gatherer — horizontal / vertical segments, the corridor parts, cut / fill, course solids, pad walls, the network,
//! parcels, the water mains, the utility network and the masses — plus the pure helpers it exports.

use cc_civil::ifc_civil_model::*;
use cc_civil::js::J;
use cc_civil::points::Pt;
use cc_civil::project::{Project, js_stringify};
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/ifc_civil_model/oracle.json")).expect("oracle fixture")
}
fn scenario() -> Value {
    serde_json::from_str(include_str!("fixtures/ifc_civil_model/scenario.json")).expect("scenario fixture")
}

/// JSON equality ignoring object key order, numbers within a relative tolerance.
fn near_same(got: &Value, want: &Value, tol: f64, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            assert!((x - y).abs() <= tol * y.abs().max(1.0), "{path}: {x} vs {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length {} vs {}", a.len(), b.len());
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                near_same(x, y, tol, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let mut ka: Vec<&String> = a.keys().collect();
            let mut kb: Vec<&String> = b.keys().collect();
            ka.sort();
            kb.sort();
            assert_eq!(ka, kb, "{path}: keys");
            for (k, v) in a {
                near_same(v, &b[k], tol, &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}
fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{m}: {a} vs {b}");
}
fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn project() -> Project {
    let sc = scenario();
    let mut p = Project::new();
    let state = sc.get("state").cloned().unwrap_or(json!({}));
    p.change("scenario", &mut |s| {
        if let (Some(dst), Some(src)) = (s.as_object_mut(), state.as_object()) {
            for (k, v) in src {
                dst.insert(k.clone(), v.clone());
            }
        }
    });
    let pts: Vec<Pt> = scenario()
        .get("points")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|q| Pt {
                    n: q.get("n").and_then(Value::as_str).unwrap_or("").to_string(),
                    x: q.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
                    y: q.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
                    z: q.get("z").and_then(Value::as_f64),
                    d: q.get("d").and_then(Value::as_str).unwrap_or("").to_string(),
                    blk: None,
                })
                .collect()
        })
        .unwrap_or_default();
    p.set_points(pts, "ground");
    p
}

fn opts() -> Value {
    scenario().get("opts").cloned().unwrap_or(json!({}))
}

#[test]
fn pure_helpers_match_the_js_module() {
    let o = fixture();
    let pure = &o["pure"];
    same(&transition_types(), &pure["transitionTypes"], "TRANSITION_TYPES");
    let mut p = project();
    let als = p.state.get("alignments").and_then(Value::as_array).cloned().unwrap_or_default();
    let a1 = als.first().cloned().expect("a1");
    let al1 = p.alignment(&a1);
    let prof1 = p.design_profile(&a1);
    same(&Value::Array(horizontal_segments(&al1)), &pure["horizontalSegments"], "horizontalSegments(a1)");
    same(&Value::Array(vertical_segments(&prof1, &al1).unwrap_or_default()), &pure["verticalSegments"], "verticalSegments(a1)");
    let a2 = als.get(2).cloned().expect("a2");
    let al2 = p.alignment(&a2);
    let prof2 = p.design_profile(&a2);
    same(&Value::Array(horizontal_segments(&al2)), &pure["horizontalSegmentsCurve"], "horizontalSegments(a2)");
    same(&Value::Array(vertical_segments(&prof2, &al2).unwrap_or_default()), &pure["verticalSegmentsCurve"], "verticalSegments(a2)");
    // a bad profile / alignment has no vertical segments
    let mut bad = (*prof1).clone();
    bad.errors.push("x".into());
    assert!(vertical_segments(&bad, &al1).is_none(), "a bad profile has none");

    let ro = |name: &str, units: &str| -> Value {
        Value::Array(rail_outline(name, units).into_iter().map(|(o, z)| json!({ "o": o, "z": z })).collect())
    };
    same(&ro("60E1", "m"), &pure["railOutlineM"], "railOutline 60E1 m");
    same(&ro("115RE", "ft"), &pure["railOutlineFt"], "railOutline 115RE ft");
    assert_eq!(rail_outline("nope", "m"), rail_outline("60E1", "m"), "an unknown section falls back to 60E1");

    let codes = ["CL", "LANE", "EOP", "SH_L", "FL_L", "TOC", "BOC", "BC", "STRIP", "WALK", "DL", "XX", ""];
    let got: Value =
        Value::Array(codes.iter().map(|c| Value::Array(vec![json!(c), part_of(Some(c)).map_or(Value::Null, |x| json!(x))])).collect());
    same(&got, &pure["partOf"], "partOf");
    assert_eq!(part_of(None), None);

    let mut m = mesh_of(false);
    m.tri((0.0, 0.0, 0.0), (3.0, 0.0, 0.0), (0.0, 4.0, 0.0));
    m.quad((1.0, 1.0, 2.0), (2.0, 1.0, 2.0), (2.0, 2.0, 2.0), (1.0, 2.0, 2.0));
    let built = m.clone().done().expect("mesh");
    near(mesh_area(&built), pure["meshArea"].as_f64().unwrap_or(f64::NAN), 1e-12, "meshArea");
    near(m.area(), pure["meshArea"].as_f64().unwrap_or(f64::NAN), 1e-12, "meshArea on the builder");
    // welded on exact coordinates
    let mut w = mesh_of(true);
    w.tri((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0));
    w.quad((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 1.0, 0.0), (0.0, 1.0, 0.0));
    let wm = w.done().expect("welded");
    assert_eq!(wm.pos.len() / 3, 4, "four shared vertices");
    assert_eq!(wm.idx.len(), 9, "three triangles");
    assert!(wm.closed);

    let empty = Project::new();
    let mut empty = empty;
    let em = civil_ifc_model(&mut empty, &json!({}));
    assert_eq!(model_empty(&em), pure["emptyModelEmpty"].as_bool().unwrap_or(false));
    assert!(model_empty(&em), "an empty project has nothing to write");
}

#[test]
fn model_matches_the_node_oracle() {
    let o = fixture();
    let want = &o["model"];
    let mut p = project();
    let got = civil_ifc_model(&mut p, &opts());
    near_same(&got, want, 1e-7, "model");
    assert_eq!(model_empty(&got), o["pure"]["modelEmpty"].as_bool().unwrap_or(true));

    // the shape of what was gathered
    assert_eq!(got["alignments"].as_array().map(Vec::len), Some(3), "three alignments");
    assert_eq!(got["corridors"].as_array().map(Vec::len), Some(2), "two corridors");
    assert_eq!(got["surfaces"].as_array().map(Vec::len), Some(2), "eg and fg");
    assert_eq!(got["pads"].as_array().map(Vec::len), Some(1), "one pad");
    assert_eq!(got["pads"][0]["walls"].as_array().map(Vec::len), Some(1), "one retaining wall run");
    assert_eq!(got["pads"][0]["walls"][0]["mesh"]["closed"], json!(true), "the wall is a closed solid");
    assert_eq!(got["network"]["structures"].as_array().map(Vec::len), Some(3), "three structures");
    assert_eq!(got["network"]["structures"][0]["typeName"], json!("MH 1200"), "the structure type's name");
    assert_eq!(got["network"]["structures"][2]["shape"], json!("rect"), "a rectangular inlet");
    assert_eq!(got["network"]["structures"][2]["predefined"], json!("SUMP"), "an inlet is a SUMP");
    assert_eq!(got["network"]["pipes"].as_array().map(Vec::len), Some(2), "two pipes");
    assert_eq!(got["parcels"].as_array().map(Vec::len), Some(1), "one parcel");
    assert_eq!(got["masses"].as_array().map(Vec::len), Some(1), "one mass");
    assert_eq!(got["landscape"], json!([]), "the Landscape workspace is not in the Rust project yet");
    assert!(got.get("water").is_some(), "the water mains are gathered from the state");
    assert!(got.get("utilities").is_some(), "the utility network is gathered from the state");
    // superelevation: the transition stations of the curved corridor
    let a2 = got["alignments"].as_array().and_then(|a| a.iter().find(|x| x["id"] == json!("a2"))).cloned().unwrap_or(Value::Null);
    let events = a2["superEvents"].as_array().cloned().unwrap_or_default();
    assert!(events.len() >= 8, "the curved road's transition stations");
    assert!(events.iter().any(|e| e["R"].as_f64().is_some_and(|r| r < 0.0)), "the outside lane rising");
    // the pavement courses: 4 lane courses + 2 walk courses? (two lanes a side, two layers each, plus a walk each side = 10)
    let c1 = got["corridors"].as_array().and_then(|a| a.iter().find(|x| x["id"] == json!("a1"))).cloned().unwrap_or(Value::Null);
    assert_eq!(c1["courses"].as_array().map(Vec::len), Some(8), "two lanes x two layers x two sides");
    let course = c1["courses"][0].clone();
    assert!(course["mesh"]["closed"] == json!(true), "a course solid is closed");
    // the closed course solid holds its volume
    let pos: Vec<f64> = course["mesh"]["pos"].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let idx: Vec<usize> =
        course["mesh"]["idx"].as_array().map(|a| a.iter().filter_map(Value::as_u64).map(|v| v as usize).collect()).unwrap_or_default();
    let mut vol = 0.0;
    for t in idx.chunks(3) {
        if t.len() < 3 {
            continue;
        }
        let (a, b, c) = (t[0] * 3, t[1] * 3, t[2] * 3);
        let p = |i: usize| pos.get(i).copied().unwrap_or(0.0);
        vol += (p(a) * (p(b + 1) * p(c + 2) - p(b + 2) * p(c + 1)) - p(a + 1) * (p(b) * p(c + 2) - p(b + 2) * p(c))
            + p(a + 2) * (p(b) * p(c + 1) - p(b + 1) * p(c)))
            / 6.0;
    }
    near(vol, course["volume"].as_f64().unwrap_or(f64::NAN), 0.02, "the course solid's volume (outward faces)");
    // the assembly text is the English IFC file data
    assert!(c1["assembly"].as_str().is_some_and(|s| s.starts_with("L: lane 3.6 m") && s.contains(" | R: ")), "{}", c1["assembly"]);
}

#[test]
fn the_model_shapes_are_what_the_writer_expects() {
    // a quick guard on the surface mesh form and the network's predefined types
    let mut p = project();
    let got = civil_ifc_model(&mut p, &opts());
    let eg = &got["surfaces"][0];
    assert_eq!(eg["key"], json!("eg"));
    assert!(eg["mesh"]["pos"].as_array().is_some_and(|a| a.len() % 3 == 0 && !a.is_empty()));
    assert!(eg["mesh"]["idx"].as_array().is_some_and(|a| a.len() % 3 == 0 && !a.is_empty()));
    assert_eq!(eg["npts"], json!(eg["mesh"]["pos"].as_array().map(|a| a.len() / 3).unwrap_or(0)));
    assert_eq!(eg["ntris"], json!(eg["mesh"]["idx"].as_array().map(|a| a.len() / 3).unwrap_or(0)));
}

fn rail_fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/ifc_civil_model/rail_oracle.json")).expect("rail oracle fixture")
}

#[test]
fn railway_track_solids_match_the_js_builder() {
    // The Rust corridor builder does not build a railway's track sections yet (`corridor.js` 0.7.1 71.26 is a
    // later dependency), so `track_solids` is checked with the JS builder's own corridor info.
    let o = rail_fixture();
    let info = o["info"].clone();
    assert!(info["rail"].is_object(), "the info carries the rail settings and quantities");
    let got = track_solids(&info, "m").expect("track solids");
    near_same(&got, &o["track"], 1e-7, "track");
    assert_eq!(got["rails"].as_array().map(Vec::len), Some(2), "one track, two rails");
    assert_eq!(got["rails"][0]["profile"], json!("60E1"), "the rail section");
    assert!(got["rails"][0]["mesh"]["closed"] == json!(true), "a rail is a closed solid");
    assert!(got["ballast"]["closed"] == json!(true), "the ballast bed is a closed solid");
    assert!(got["sub"]["closed"] == json!(true), "the sub-ballast is a closed solid");
    let sleepers = got["sleepers"].as_array().cloned().unwrap_or_default();
    assert_eq!(sleepers.len(), 1, "one track's sleepers");
    assert!(sleepers[0]["at"].as_array().is_some_and(|a| !a.is_empty()), "sleepers placed along the track");
    assert!(got["base"].as_f64().is_some_and(|b| b > 1400.0), "the rail centres' base (mm)");
    // fewer than two track sections: null
    let mut one = info.clone();
    if let Some(secs) = one.get_mut("sections").and_then(Value::as_array_mut) {
        secs.truncate(1);
    }
    assert!(track_solids(&one, "m").is_none(), "one section has no solid");
    assert!(track_solids(&json!({ "sections": [] }), "m").is_none(), "no rail info: none");
}
