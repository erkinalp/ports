//! target-lines.js (0.13.2 #2598): `segDist` (the distance to a plan polyline) and `targetNear` (the nearest feature
//! line / alignment / offset alignment within a tolerance of a world point, optionally limited to some kinds).

use cc_civil::project::Project;
use cc_civil::target_lines::{seg_dist, target_near};
use serde_json::json;

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
}
fn project() -> Project {
    let mut p = Project::new();
    p.change("setup", &mut |s| {
        s["features"] = json!([
            { "id": "f1", "name": "Edge line", "pts": [{ "x": -50, "y": 20, "z": 0 }, { "x": 1050, "y": 20, "z": 0 }], "closed": false, "use": "off" },
            { "id": "f2", "name": "Far line", "pts": [{ "x": -50, "y": 40, "z": 0 }, { "x": 1050, "y": 40, "z": 0 }], "closed": false, "use": "off" }
        ]);
        s["alignments"] = json!([
            { "id": "a1", "name": "Road", "start": 0,
              "pis": [{ "x": 0, "y": 0, "r": 0 }, { "x": 1000, "y": 0, "r": 0 }],
              "pvis": [{ "sta": 0, "z": 100, "L": 0 }, { "sta": 1000, "z": 100, "L": 0 }] },
            { "id": "a2", "name": "Target road", "start": 0,
              "pis": [{ "x": 0, "y": 20, "r": 0 }, { "x": 1000, "y": 20, "r": 0 }],
              "pvis": [{ "sta": 0, "z": 100, "L": 0 }, { "sta": 1000, "z": 100, "L": 0 }] }
        ]);
        s["offsetAlignments"] = json!([
            { "id": "oa1", "name": "Right edge", "parent": "a1",
              "hz": [{ "sta": 0, "off": 20 }, { "sta": 1000, "off": 20 }], "vt": [{ "sta": 0, "slope": 0 }] }
        ]);
    });
    p
}

#[test]
fn seg_dist_to_a_polyline() {
    let line = [(0.0, 0.0), (10.0, 0.0)];
    near(seg_dist(&line, 5.0, 3.0), 3.0, 1e-12, "perpendicular from a segment");
    near(seg_dist(&line, -5.0, 0.0), 5.0, 1e-12, "beyond the start: the start point");
    near(seg_dist(&line, 15.0, 4.0), 41.0_f64.sqrt(), 1e-12, "beyond the end: the end point (sqrt(5² + 4²))");
    let point = [(0.0, 0.0), (0.0, 0.0)];
    near(seg_dist(&point, 3.0, 4.0), 5.0, 1e-12, "a zero-length segment is its point");
    assert!(seg_dist(&[], 0.0, 0.0).is_infinite(), "no segment, no distance");
}

#[test]
fn target_near_picks_the_nearest_line_and_honours_the_kinds() {
    let mut p = project();
    // 0.5 from the feature line and the target alignment, 19.5 from the far one: the feature comes first in the order
    let hit = target_near(&mut p, 500.0, 20.5, 2.0, None).expect("a nearest line");
    assert_eq!(hit["from"], json!({ "kind": "feature", "id": "f1" }), "{hit}");
    assert_eq!(hit["name"], json!("Edge line"));
    assert_eq!(hit["what"], json!("feature"));
    assert_eq!(hit.get("d").and_then(serde_json::Value::as_f64).is_some(), true);
    near(hit["d"].as_f64().unwrap(), 0.5, 1e-9, "the distance to the line");
    // narrow to alignments: the target alignment at the same 0.5
    let al = target_near(&mut p, 500.0, 20.5, 2.0, Some(&["alignment"])).expect("the alignment");
    assert_eq!(al["from"], json!({ "kind": "alignment", "id": "a2" }), "{al}");
    assert_eq!(al["what"], json!("alignment"));
    near(al["d"].as_f64().unwrap(), 0.5, 1e-9, "the alignment's distance");
    // the far feature at 4 ft, within 5
    let far = target_near(&mut p, 500.0, 36.0, 5.0, None).expect("the far feature");
    assert_eq!(far["from"], json!({ "kind": "feature", "id": "f2" }), "{far}");
    near(far["d"].as_f64().unwrap(), 4.0, 1e-9, "4 ft away");
    // the offset alignment 20 ft to the right (-y)
    let off = target_near(&mut p, 500.0, -20.0, 1.0, Some(&["offset"])).expect("the offset alignment");
    assert_eq!(off["from"], json!({ "kind": "offset", "id": "oa1" }), "{off}");
    assert_eq!(off["name"], json!("Right edge"));
    assert_eq!(off["what"], json!("offset"));
    near(off["d"].as_f64().unwrap(), 0.0, 1e-6, "on the offset line");
    // nothing near, a zero tolerance, a non-finite point
    assert!(target_near(&mut p, 500.0, 100.0, 10.0, None).is_none(), "nothing within 10 ft");
    assert!(target_near(&mut p, 500.0, 20.0, 0.0, None).is_none(), "tol must be positive");
    assert!(target_near(&mut p, f64::NAN, 20.0, 2.0, None).is_none(), "a non-finite point");
}
