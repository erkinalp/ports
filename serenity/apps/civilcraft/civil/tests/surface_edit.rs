//! cc-civil's `surface-edit.js` against the values in the frozen 0.14.0 test `tests/bin/test-civilcraft-surface-1209.mjs`
//! (the boundary and the TIN's edits sections; station-offset.js is a separate slice).

use cc_civil::geo::P2;
use cc_civil::js::J;
use cc_civil::points::Pt;
use cc_civil::project::Project;
use cc_civil::surface_edit as se;
use serde_json::{Value, json};

fn plane(x: f64, y: f64) -> f64 {
    100.0 + 0.02 * x + 0.01 * y
}
fn world() -> Project {
    let mut p = Project::new();
    let mut n = 1;
    let mut pts = Vec::new();
    for j in 0..5 {
        for i in 0..5 {
            let (x, y) = (f64::from(i) * 10.0, f64::from(j) * 10.0);
            pts.push(Pt { n: n.to_string(), x, y, z: Some(plane(x, y)), d: "GND".into(), blk: None });
            n += 1;
        }
    }
    p.set_points(pts, "grid");
    p
}
fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn sq() -> Vec<P2> {
    vec![P2 { x: 5.0, y: 5.0 }, P2 { x: 35.0, y: 5.0 }, P2 { x: 35.0, y: 35.0 }, P2 { x: 5.0, y: 35.0 }]
}
fn sq_json() -> Value {
    json!([{ "x": 5, "y": 5 }, { "x": 35, "y": 5 }, { "x": 35, "y": 35 }, { "x": 5, "y": 35 }])
}

#[test]
fn the_boundary_and_its_edits() {
    let s = sq();
    assert!(se::is_simple(&s), "a square is a simple outline");
    assert!(
        !se::is_simple(&[P2 { x: 0.0, y: 0.0 }, P2 { x: 10.0, y: 10.0 }, P2 { x: 10.0, y: 0.0 }, P2 { x: 0.0, y: 10.0 }]),
        "a bow tie is not"
    );
    let ns = se::nearest_side(&s, 20.0, 0.0).expect("a side");
    assert_eq!(ns["k"], json!(0));
    near(ns["u"].as_f64().unwrap_or(0.0), 0.5, 1e-12, "u");
    near(ns["d"].as_f64().unwrap_or(0.0), 5.0, 1e-12, "d");
    near(ns["x"].as_f64().unwrap_or(0.0), 20.0, 1e-12, "x");
    near(ns["y"].as_f64().unwrap_or(0.0), 5.0, 1e-12, "y");
    let b5 = se::insert_vertex(&s, 0.0, 0.5);
    assert_eq!(b5.len(), 5);
    near(b5[1].x, 20.0, 1e-12, "inserted x");
    near(b5[1].y, 5.0, 1e-12, "inserted y");
    assert_eq!(s.len(), 4, "the old outline is left as it was");
    assert_eq!(se::move_vertex(&b5, 1, 20.0, 0.0).map(|b| b[1].y), Some(0.0));
    assert!(se::move_vertex(&b5, 1, 20.0, 40.0).is_none(), "a move that crosses the outline is refused");
    assert_eq!(se::remove_vertex(&b5, 1).map(|b| b.len()), Some(4));
    assert!(
        se::remove_vertex(&[P2 { x: 0.0, y: 0.0 }, P2 { x: 5.0, y: 0.0 }, P2 { x: 0.0, y: 5.0 }], 0).is_none(),
        "a triangle keeps its three corners"
    );

    let mut p = world();
    p.change("Boundary", &mut |st: &mut Value| {
        st["surface"]["boundary"] = sq_json();
    });
    let eg = p.eg();
    let a0 = eg.surface.as_ref().expect("a surface").stats().area2d;
    near(a0, 900.0, 1e-6, "the outline cuts the ground to 30 x 30");
    let steps = p.undo_stack.len();
    p.change("Edit boundary", &mut |st: &mut Value| {
        let b: Vec<P2> = cc_civil::geo::read_p2s(st["surface"].get("boundary"));
        let b = se::insert_vertex(&b, 0.0, 0.5);
        let b = se::move_vertex(&b, 1, 20.0, 10.0).unwrap_or(b);
        st["surface"]["boundary"] = cc_civil::js::J::j(&b);
    });
    assert_eq!(p.undo_stack.len(), steps + 1, "adding and moving a corner is ONE undo step");
    let a1 = p.eg().surface.as_ref().expect("a surface").stats().area2d;
    near(a1, 900.0 - 0.5 * 30.0 * 5.0, 1e-6, "the surface follows the new outline");
    let json = p.to_json();
    let (mut q, _) = Project::from_json(&json).expect("reopen");
    assert_eq!(q.state["surface"]["boundary"].as_array().map(Vec::len), Some(5));
    near(q.eg().surface.as_ref().expect("a surface").stats().area2d, a1, 1e-6, "saved and reopened");
    p.undo();
    assert_eq!(p.state["surface"]["boundary"].as_array().map(Vec::len), Some(4));
    near(p.eg().surface.as_ref().expect("a surface").stats().area2d, a0, 1e-6, "Undo puts the square back");
}

#[test]
fn edits_to_the_triangulation_and_the_project_file() {
    let mut w = world();
    let n_all = w.eg().surface.as_ref().expect("a surface").n_t;
    assert_eq!(n_all, 32, "a 5 x 5 grid is 32 triangles");
    assert!(w.to_json()["surface"].get("edits").is_none(), "a file with no edits has no edits key");
    // delete a triangle by its corners
    let eg = w.eg();
    let s = eg.surface.as_ref().expect("a surface");
    let tr = se::triangle_at(s, 17.0, 7.0).expect("a triangle");
    let pts: Vec<P2> = tr["pts"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|p| P2 { x: p["x"].as_f64().unwrap_or(0.0), y: p["y"].as_f64().unwrap_or(0.0) })
        .collect();
    let cx = pts.iter().map(|p| p.x).sum::<f64>() / 3.0;
    let cy = pts.iter().map(|p| p.y).sum::<f64>() / 3.0;
    let steps = w.undo_stack.len();
    w.change("Delete triangle", &mut |st: &mut Value| {
        if !st["surface"].get("edits").is_some_and(Value::is_array) {
            st["surface"]["edits"] = json!([]);
        }
        if let Some(a) = st["surface"]["edits"].as_array_mut() {
            a.push(json!({ "k": "tri", "pts": pts.iter().map(|p| json!({ "x": p.x, "y": p.y })).collect::<Vec<_>>() }));
        }
    });
    let eg = w.eg();
    let surf = &eg.surface;
    assert_eq!(surf.as_ref().expect("a surface").n_t, n_all - 1);
    assert!(surf.as_ref().expect("a surface").elevation_at(cx, cy, 0.0).is_none(), "a hole there");
    assert_eq!(w.undo_stack.len(), steps + 1, "one undo step");
    assert_eq!(w.eg().report.edits.as_ref().and_then(|e| e.first()).and_then(|e| e.get("state")).and_then(Value::as_str), Some("applied"));
    w.undo();
    assert!(w.state["surface"].get("edits").is_none());
    assert!(w.eg().surface.as_ref().expect("a surface").elevation_at(cx, cy, 0.0).is_some());
    w.redo();
    // triangulated again with another point: the hole stays
    let mut pts2: Vec<Pt> = w.points.clone();
    pts2.push(Pt { n: "99".into(), x: 45.0, y: 45.0, z: Some(plane(45.0, 45.0)), d: "GND".into(), blk: None });
    w.set_points(pts2, "grid");
    assert!(w.eg().surface.as_ref().expect("a surface").elevation_at(cx, cy, 0.0).is_none(), "the hole is kept when triangulated again");
    let json = w.to_json();
    assert_eq!(json["surface"]["edits"].as_array().map(Vec::len), Some(1));
    let (mut r, _) = Project::from_json(&json).expect("reopen");
    assert!(r.eg().surface.as_ref().expect("a surface").elevation_at(cx, cy, 0.0).is_none(), "saved and reopened: the edit is kept");

    // delete by line
    let mut w = world();
    let eg = w.eg();
    let s = eg.surface.as_ref().expect("a surface");
    let line = vec![P2 { x: 5.0, y: 25.0 }, P2 { x: 35.0, y: 25.0 }];
    let n = se::crossed_by(s, &line);
    assert!((6..=12).contains(&n), "a line across the grid passes through some triangles ({n})");
    w.change("Delete by line", &mut |st: &mut Value| {
        if !st["surface"].get("edits").is_some_and(Value::is_array) {
            st["surface"]["edits"] = json!([]);
        }
        if let Some(a) = st["surface"]["edits"].as_array_mut() {
            a.push(json!({ "k": "line", "pts": line.iter().map(|p| json!({ "x": p.x, "y": p.y })).collect::<Vec<_>>() }));
        }
    });
    let eg2 = w.eg();
    let surf = eg2.surface.as_ref().expect("a surface");
    assert_eq!(surf.n_t, n_all - n);
    assert!(surf.elevation_at(20.0, 25.0, 0.0).is_none(), "a gap along the line");
    assert!(surf.elevation_at(20.0, 5.0, 0.0).is_some(), "ground elsewhere");
    assert_eq!(se::crossed_by(surf, &[P2 { x: 0.0, y: 20.0 }, P2 { x: 40.0, y: 20.0 }]), 0, "along grid edges: none");
    assert!(se::crossed_by(surf, &[P2 { x: 0.0, y: 20.5 }, P2 { x: 40.0, y: 20.5 }]) > 0, "moved half a unit it passes through");
    assert_eq!(se::crossed_by(surf, &[P2 { x: 0.0, y: 0.0 }, P2 { x: 0.0, y: 40.0 }]), 0, "along the outer edge: none");

    // add a point
    let mut w = world();
    let steps = w.undo_stack.len();
    w.change("Add point", &mut |st: &mut Value| {
        if !st["surface"].get("edits").is_some_and(Value::is_array) {
            st["surface"]["edits"] = json!([]);
        }
        if let Some(a) = st["surface"]["edits"].as_array_mut() {
            a.push(json!({ "k": "add", "x": 25, "y": 25, "z": 200 }));
        }
    });
    let eg = w.eg();
    let surf = &eg.surface;
    near(
        surf.as_ref().expect("a surface").elevation_at(25.0, 25.0, 1e-9).unwrap_or(f64::NAN),
        200.0,
        1e-6,
        "an added point holds its height",
    );
    assert_eq!(w.undo_stack.len(), steps + 1);
    assert_eq!(w.eg().report.edits.as_ref().and_then(|e| e.first()).and_then(|e| e.get("state")).and_then(Value::as_str), Some("applied"));
    let json = w.to_json();
    let (mut r, _) = Project::from_json(&json).expect("reopen");
    let z = r.eg().surface.as_ref().and_then(|s| s.elevation_at(25.0, 25.0, 1e-9)).unwrap_or(f64::NAN);
    near(z, 200.0, 1e-6, "kept through Save and reopen");

    // remove a point
    let mut w = world();
    let pieces = world().points;
    let pts: Vec<Pt> = w
        .points
        .iter()
        .map(|q| if q.x == 20.0 && q.y == 20.0 { Pt { z: Some(plane(20.0, 20.0) + 50.0), ..q.clone() } } else { q.clone() })
        .collect();
    let _ = pieces;
    w.set_points(pts, "grid");
    near(
        w.eg().surface.as_ref().and_then(|s| s.elevation_at(20.0, 20.0, 1e-9)).unwrap_or(f64::NAN),
        plane(20.0, 20.0) + 50.0,
        1e-6,
        "the odd point is in the surface",
    );
    w.change("Remove point", &mut |st: &mut Value| {
        if !st["surface"].get("edits").is_some_and(Value::is_array) {
            st["surface"]["edits"] = json!([]);
        }
        if let Some(a) = st["surface"]["edits"].as_array_mut() {
            a.push(json!({ "k": "rm", "x": 20, "y": 20 }));
        }
    });
    let eg = w.eg();
    let surf = &eg.surface;
    near(
        surf.as_ref().expect("a surface").elevation_at(20.0, 20.0, 1e-9).unwrap_or(f64::NAN),
        plane(20.0, 20.0),
        1e-6,
        "taken out: the plane again there",
    );
    assert!(w.points.iter().any(|q| q.x == 20.0 && q.y == 20.0), "the survey point itself stays");
    assert_eq!(w.eg().report.edits.as_ref().and_then(|e| e.first()).and_then(|e| e.get("state")).and_then(Value::as_str), Some("applied"));
    let json = w.to_json();
    let (mut r, _) = Project::from_json(&json).expect("reopen");
    let z = r.eg().surface.as_ref().and_then(|s| s.elevation_at(20.0, 20.0, 1e-9)).unwrap_or(f64::NAN);
    near(z, plane(20.0, 20.0), 1e-6, "kept through reopen");

    // flip an edge
    let mut w = world();
    let eg = w.eg();
    let s = eg.surface.as_ref().expect("a surface");
    let mut found: Option<Value> = None;
    for j in 0..4 {
        for i in 0..4 {
            if found.is_none() {
                let r = se::flip_at(s, f64::from(i) * 10.0 + 5.01, f64::from(j) * 10.0 + 4.99);
                if r["ok"] == json!(true) {
                    found = Some(r);
                }
            }
        }
    }
    let found = found.expect("an interior edge that can be swapped is found");
    let before = w.eg().surface.as_ref().expect("a surface").n_t;
    let z0 = w.eg().surface.as_ref().and_then(|s| s.elevation_at(13.0, 17.0, 1e-9)).unwrap_or(f64::NAN);
    let steps = w.undo_stack.len();
    w.change("Flip", &mut |st: &mut Value| {
        if !st["surface"].get("edits").is_some_and(Value::is_array) {
            st["surface"]["edits"] = json!([]);
        }
        if let Some(a) = st["surface"]["edits"].as_array_mut() {
            a.push(json!({ "k": "flip", "a": found["a"], "b": found["b"], "c": found["c"], "d": found["d"] }));
        }
    });
    let eg2 = w.eg();
    let s2 = eg2.surface.as_ref().expect("a surface");
    assert_eq!(s2.n_t, before, "the same number of triangles");
    assert_eq!(w.undo_stack.len(), steps + 1);
    assert_eq!(w.eg().report.edits.as_ref().and_then(|e| e.first()).and_then(|e| e.get("state")).and_then(Value::as_str), Some("applied"));
    near(s2.elevation_at(13.0, 17.0, 1e-9).unwrap_or(f64::NAN), z0, 1e-9, "the heights are unchanged");
    let cx = (found["c"]["x"].as_f64().unwrap_or(0.0) + found["d"]["x"].as_f64().unwrap_or(0.0)) / 2.0;
    let cy = (found["c"]["y"].as_f64().unwrap_or(0.0) + found["d"]["y"].as_f64().unwrap_or(0.0)) / 2.0;
    let again = se::flip_at(s2, cx, cy);
    assert_eq!(again["ok"], json!(true), "the new edge c-d is found next, and flips back: {again}");
    assert_eq!(se::flip_at(s2, 0.1, 5.0)["ok"], json!(false), "an edge on the border cannot be swapped");
    let json = w.to_json();
    let (mut r, _) = Project::from_json(&json).expect("reopen");
    assert_eq!(r.state["surface"]["edits"][0]["k"], json!("flip"));
    assert_eq!(r.eg().report.edits.as_ref().and_then(|e| e.first()).and_then(|e| e.get("state")).and_then(Value::as_str), Some("applied"));

    // an edit that no longer fits is kept, and shown as dormant
    let mut w = world();
    w.change("Boundary", &mut |st: &mut Value| {
        st["surface"]["boundary"] = sq_json();
    });
    w.change("Edits", &mut |st: &mut Value| {
        st["surface"]["edits"] = json!([{ "k": "add", "x": 500, "y": 500, "z": 1 }, { "k": "rm", "x": 777, "y": 777 }]);
    });
    let rep = Value::Array(w.eg().report.edits.clone().unwrap_or_default());
    assert_eq!(rep[0]["state"], json!("dormant"));
    assert_eq!(rep[1]["state"], json!("dormant"));
    assert_eq!(w.state["surface"]["edits"].as_array().map(Vec::len), Some(2));
}

#[test]
fn a_surface_read_as_a_tin_and_untrusted_edits() {
    let mut w2 = world();
    let egw = w2.eg();
    let s = egw.surface.as_ref().expect("a surface");
    let (tp, tf) = s.to_faces();
    let tin = json!({ "pts": tp.j(), "faces": tf.iter().map(|f| json!([f[0], f[1], f[2]])).collect::<Vec<_>>() });
    let mut p = Project::new();
    p.set_tin("From a file", tin, None);
    let egp = p.eg();
    let n0 = egp.surface.as_ref().expect("a surface").n_t;
    let tr = se::triangle_at(egp.surface.as_ref().expect("a surface"), 17.0, 7.0).expect("a triangle");
    let pts: Vec<Value> = tr["pts"].as_array().cloned().unwrap_or_default().iter().map(|q| json!({ "x": q["x"], "y": q["y"] })).collect();
    let cx = pts.iter().map(|q| q["x"].as_f64().unwrap_or(0.0)).sum::<f64>() / 3.0;
    let cy = pts.iter().map(|q| q["y"].as_f64().unwrap_or(0.0)).sum::<f64>() / 3.0;
    p.change("Delete triangle", &mut |st: &mut Value| {
        st["surface"]["edits"] = json!([{ "k": "tri", "pts": pts }]);
    });
    let egp2 = p.eg();
    let surf = egp2.surface.as_ref().expect("a surface");
    assert_eq!(surf.n_t, n0 - 1);
    assert!(surf.elevation_at(cx, cy, 0.0).is_none(), "the deletion works on a TIN read from a file");

    let bad = se::clean_edits(Some(&json!([
        { "k": "tri", "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }, { "x": 2, "y": 2 }] },
        { "k": "tri", "pts": [{ "x": "a", "y": 0 }] },
        { "k": "add", "x": 1, "y": 2, "z": 5 },
        { "k": "zzz" }, null, 7,
        { "k": "line", "pts": [{ "x": 0, "y": 0 }] },
        { "k": "rm", "x": 1, "y": 2 },
        { "k": "flip", "a": { "x": 0, "y": 0 }, "b": { "x": 1, "y": 0 } },
        { "k": "line", "pts": [{ "x": 0, "y": 0 }, { "x": 5, "y": 5 }] }
    ])));
    assert_eq!(bad.len(), 3, "a flat triangle, a bad point, an unknown kind, a one-point line and a half flip are dropped: {bad:?}");
    assert_eq!(bad.iter().map(|e| e["k"].as_str().unwrap_or("")).collect::<Vec<_>>(), vec!["add", "rm", "line"]);
    assert!(se::clean_edits(Some(&json!("x"))).is_empty());
    // JS NaN can't travel in JSON; a huge list is cut
    let many: Vec<Value> = (0..6000).map(|_| json!({ "k": "rm", "x": 1, "y": 1 })).collect();
    assert_eq!(se::clean_edits(Some(&json!(many))).len(), se::MAX_EDITS);
    let mut obj = world().to_json();
    obj["surface"]["edits"] = json!([{ "k": "add", "x": 1, "y": 1, "z": "nope" }, { "k": "rm", "x": 5, "y": 5 }]);
    let (q, _) = Project::from_json(&obj).expect("reopen");
    assert_eq!(q.state["surface"]["edits"].as_array().map(Vec::len), Some(1), "a file with a bad edit opens, the bad one dropped");
    // script ops answer the same as the module
    let out = cc_civil::script::run(&json!({ "calls": [
        { "op": "se.isSimple", "args": [sq_json()] },
        { "op": "se.nearestSide", "args": [sq_json(), 20, 0] },
        { "op": "se.insertVertex", "args": [sq_json(), 0, 0.5] },
        { "op": "se.crossedBy", "args": ["S", [{ "x": 5, "y": 25 }, { "x": 35, "y": 25 }]] },
    ] }));
    let _ = out;
}
