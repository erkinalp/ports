//! cc-civil's `terrains.js` against the values in the frozen 0.14.0 test `tests/bin/test-civilcraft-terrains.mjs`
//! (a terrain is its feature lines triangulated; exterior and interior boundaries; survey points; clipRuns) and the
//! project file's terrains. The grading of a terrain into the proposed surface (`terrainItem`) is not ported yet.

use cc_civil::featureline as fl;
use cc_civil::geo::P3;
use cc_civil::points::Pt;
use cc_civil::project::Project;
use cc_civil::terrains as tn;
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn plane(x: f64, y: f64) -> f64 {
    100.0 + 0.02 * x + 0.01 * y
}
fn f(id: &str, xy: &[(f64, f64)], extra: Value) -> Value {
    let pts: Vec<Value> = xy.iter().map(|(x, y)| json!({ "x": x, "y": y, "z": plane(*x, *y) })).collect();
    let mut v =
        json!({ "id": id, "name": format!("FL {id}"), "pts": pts, "closed": false, "use": "off", "daylight": false, "cut": 2, "fill": 3 });
    if let Some(o) = extra.as_object() {
        for (k, x) in o {
            v[k] = x.clone();
        }
    }
    v
}
fn t(extra: Value) -> Value {
    let mut v = json!({ "id": "tn1", "name": "Terrain", "on": true, "features": [], "points": [], "boundary": null, "holes": [] });
    if let Some(o) = extra.as_object() {
        for (k, x) in o {
            v[k] = x.clone();
        }
    }
    v
}

#[test]
fn a_terrain_is_its_feature_lines_triangulated() {
    let a = f("f1", &[(0.0, 0.0), (100.0, 0.0)], json!({}));
    let b = f("f2", &[(100.0, 0.0), (100.0, 60.0)], json!({}));
    let c = f("f3", &[(100.0, 60.0), (0.0, 60.0)], json!({}));
    let d = f("f4", &[(0.0, 60.0), (0.0, 0.0)], json!({}));
    let e = f("f5", &[(0.0, 0.0), (100.0, 60.0)], json!({}));
    let feats = vec![a, b, c, d, e];
    let ids: Vec<Value> = (1..=5).map(|i| json!(format!("f{i}"))).collect();
    let b = tn::build_terrain(&t(json!({ "features": ids })), &feats, &[], "ft");
    let s = b.surface.as_ref().expect("a surface");
    assert!(b.problems.is_empty(), "five lines: a surface ({:?})", b.problems);
    near(s.stats().area2d, 6000.0, 1e-9, "its plan area: 100 × 60");
    near(s.elevation_at(37.0, 22.0, 1e-9).unwrap_or(f64::NAN), plane(37.0, 22.0), 1e-12, "it is the plane (37, 22)");
    near(s.elevation_at(80.0, 10.0, 1e-9).unwrap_or(f64::NAN), plane(80.0, 10.0), 1e-12, "(80, 10)");
    assert!(s.elevation_at(120.0, 30.0, 1e-9).is_none(), "nothing outside its lines");
    near(s.stats().min_z, 100.0, 1e-12, "lowest 100");
    near(s.stats().max_z, plane(100.0, 60.0), 1e-12, "highest at (100, 60)");
    assert_eq!(b.counts_features, 5);
    assert_eq!(b.outer.as_ref().map(Vec::len), Some(4), "no boundary set: it ends at the outline round its lines");
    assert_eq!(
        tn::build_terrain(&t(json!({ "features": ["f1"] })), &feats[..1], &[], "ft").problems.len(),
        1,
        "one straight line: no surface, said"
    );
    assert_eq!(tn::build_terrain(&t(json!({})), &[], &[], "ft").problems.len(), 1, "an empty terrain: no surface, said");
    let miss = tn::build_terrain(&t(json!({ "features": ["f1", "f2", "f3", "f999"] })), &feats, &[], "ft");
    assert!(miss.surface.is_some() && miss.notes.len() == 1, "a line that is gone is left out with a note");
}

#[test]
fn exterior_and_interior_boundaries() {
    let l = f("f10", &[(0.0, 0.0), (100.0, 0.0), (100.0, 40.0), (40.0, 40.0), (40.0, 100.0), (0.0, 100.0)], json!({ "closed": true }));
    let rib = f("f11", &[(10.0, 10.0), (90.0, 30.0)], json!({}));
    let far = f("f12", &[(20.0, 20.0), (200.0, 20.0)], json!({}));
    let hole = f("f13", &[(10.0, 50.0), (30.0, 50.0), (30.0, 70.0), (10.0, 70.0)], json!({ "closed": true }));
    let open = f("f14", &[(0.0, 0.0), (50.0, 0.0), (50.0, 50.0)], json!({}));
    let feats = vec![l.clone(), rib.clone(), far.clone(), hole.clone(), open.clone()];
    let mut b = tn::build_terrain(&t(json!({ "boundary": "f10", "features": ["f11"] })), &feats, &[], "ft");
    let s = b.surface.as_ref().expect("a surface");
    assert!(b.problems.is_empty());
    near(s.stats().area2d, 6400.0, 1e-6, "its area is the L's: 6,400");
    assert!(
        s.elevation_at(70.0, 70.0, 1e-9).is_none() && s.elevation_at(20.0, 80.0, 1e-9).is_some(),
        "nothing in the notch, surface in the leg"
    );
    near(
        s.elevation_at(100.0, 20.0, 1e-9).unwrap_or(f64::NAN),
        plane(100.0, 20.0),
        1e-9,
        "the edge is at the boundary line's own elevation",
    );
    b = tn::build_terrain(&t(json!({ "boundary": "f10", "features": ["f11"], "holes": ["f13"] })), &feats, &[], "ft");
    let s = b.surface.as_ref().expect("a surface");
    near(s.stats().area2d, 6400.0 - 400.0, 1e-6, "an interior boundary 20 × 20 takes 400 out");
    assert!(s.elevation_at(20.0, 60.0, 1e-9).is_none() && s.elevation_at(20.0, 80.0, 1e-9).is_some(), "no surface inside it");
    near(s.elevation_at(10.0, 60.0, 1e-9).unwrap_or(f64::NAN), plane(10.0, 60.0), 1e-9, "its edge is in the surface");
    b = tn::build_terrain(&t(json!({ "boundary": "f14", "features": ["f11", "f10"] })), &feats, &[], "ft");
    assert!(b.notes.len() == 1 && b.surface.is_some(), "an open line cannot be a boundary: noted, the terrain is built without it");
    // clipRuns: a line that runs past the boundary is cut exactly at it
    let outer = tn::build_terrain(&t(json!({ "boundary": "f10" })), &feats, &[], "ft").outer.unwrap_or_default();
    let far_pts: Vec<P3> = cc_civil::geo::read_p3s(far.get("pts")).iter().map(|p| P3 { x: p.x, y: p.y, z: plane(p.x, p.y) }).collect();
    let ring_z: Vec<P3> = outer.iter().map(|p| P3 { x: p.x, y: p.y, z: p.z }).collect();
    let runs = tn::clip_runs(&far_pts, &[ring_z], &|x, _y| x < 100.0, 0.0);
    assert_eq!(runs.len(), 1, "clipRuns: one run");
    assert_eq!(runs[0].len(), 2);
    let end = runs[0][1];
    near(end.x, 100.0, 1e-9, "cut at x = 100 exactly");
    near(end.y, 20.0, 1e-9, "y");
    near(end.z, plane(100.0, 20.0), 1e-12, "at the line's own elevation there");
    let ring = vec![
        P3 { x: 100.0, y: 0.0, z: 0.0 },
        P3 { x: 150.0, y: 0.0, z: 0.0 },
        P3 { x: 150.0, y: 40.0, z: 0.0 },
        P3 { x: 100.0, y: 40.0, z: 0.0 },
    ];
    let back = tn::clip_runs(&far_pts, &[ring], &|x, _y| !(x > 100.0 && x < 150.0), 0.05);
    assert_eq!(back.len(), 2, "with a setback: two stretches");
    near(back[0][1].x, 99.95, 1e-12, "stop 0.05 short of the ring");
    near(back[1][0].x, 150.05, 1e-12, "and the far side");
}

#[test]
fn survey_points_and_the_project_file() {
    let points: Vec<Pt> = vec![
        Pt { n: "1".into(), x: 0.0, y: 0.0, z: Some(10.0), d: "A".into(), blk: None },
        Pt { n: "2".into(), x: 50.0, y: 0.0, z: Some(11.0), d: "A".into(), blk: None },
        Pt { n: "3".into(), x: 50.0, y: 50.0, z: Some(12.0), d: "A".into(), blk: None },
        Pt { n: "4".into(), x: 0.0, y: 50.0, z: Some(13.0), d: "A".into(), blk: None },
        Pt { n: "5".into(), x: 25.0, y: 25.0, z: Some(20.0), d: "A".into(), blk: None },
    ];
    let b = tn::build_terrain(&t(json!({ "points": ["1", "2", "3", "4", "5", "77"] })), &[], &points, "ft");
    let s = b.surface.as_ref().expect("a surface");
    assert_eq!(b.counts_points, 5);
    assert_eq!(b.notes.len(), 1, "a point that is gone is noted");
    near(s.elevation_at(25.0, 25.0, 1e-9).unwrap_or(f64::NAN), 20.0, 1e-12, "through the middle point");
    near(s.stats().area2d, 2500.0, 1e-9, "area 50 × 50");

    // cleanTerrain (untrusted)
    let raw = json!({ "id": "bad", "name": "\u{0}Terrain\u{1}".repeat(100), "on": false, "use": "somewhere",
        "features": ["f1", "x", "f1", 5], "points": [1, "2", null, {}], "boundary": "x", "holes": ["f2", "y"],
        "filters": ["tf1", "bad"], "objects": [{ "kind": "pad", "id": "p1" }, { "kind": "pad", "id": "p1" }, { "kind": "x", "id": "p9" }],
        "contours": true, "view3d": "yes" });
    let c = tn::clean_terrain(Some(&raw)).expect("cleaned");
    assert!(c["id"].is_null(), "a bad id is dropped for the project to make one");
    assert!(c["name"].as_str().unwrap_or("").chars().count() <= 120 && !c["name"].as_str().unwrap_or("").chars().any(|ch| ch.is_control()));
    assert_eq!(c["on"], json!(false));
    assert!(c.get("use").is_none(), "an unknown use is dropped");
    assert_eq!(c["features"], json!(["f1"]), "feature ids cleaned and made unique");
    assert_eq!(c["points"], json!(["1", "2"]));
    assert!(c["boundary"].is_null());
    assert_eq!(c["holes"], json!(["f2"]));
    assert_eq!(c["filters"], json!(["tf1"]));
    assert_eq!(c["objects"], json!([{ "kind": "pad", "id": "p1" }]));
    assert_eq!(c["contours"], json!(true));
    assert!(c.get("view3d").is_none(), "only true is kept");
    assert!(tn::clean_terrain(Some(&json!(5))).is_none());
    // project file round trip; ids made from seq; terrains saved only when there are some
    let mut p = Project::new();
    assert!(p.to_json().get("terrains").is_none());
    p.state["units"] = json!("ft");
    p.change("Terrain", &mut |s: &mut Value| {
        s["terrains"] =
            json!([{ "id": "tn1", "name": "Pad top", "on": true, "features": ["f1"], "points": [], "boundary": null, "holes": [] }]);
    });
    let j = p.to_json();
    assert_eq!(j["terrains"].as_array().map(Vec::len), Some(1));
    assert_eq!(j["terrains"][0]["name"], json!("Pad top"));
    let (mut q, _) = Project::from_json(&j).expect("reopen");
    assert_eq!(q.state["terrains"].as_array().map(Vec::len), Some(1));
    assert_eq!(q.state["terrains"][0]["features"], json!(["f1"]));
    let nid = q.next_id("tn");
    assert!(nid.starts_with("tn") && nid != "tn1", "a new table id does not collide with the file's: {nid}");
    let bad = json!({ "format": "civilcraft-project", "version": 1, "name": "x", "units": "ft", "points": [],
        "terrains": [{ "id": "tn1", "name": "a" }, { "id": "tn1", "name": "dup" }, 7, { "name": "no id" }] });
    let (b, _) = Project::from_json(&bad).expect("open");
    assert_eq!(
        b.state["terrains"].as_array().map(Vec::len),
        Some(3),
        "untrusted terrains: junk dropped, duplicates and missing ids made new"
    );
    // flatten / stroking of a straight feature
    let f = cc_civil::featureline::Feature {
        id: Some("f1".into()),
        name: "Line".into(),
        pts: vec![P3 { x: 0.0, y: 0.0, z: 0.0 }, P3 { x: 100.0, y: 0.0, z: 10.0 }],
        bulges: Vec::new(),
        closed: false,
        use_: "off".into(),
        daylight: false,
        cut: 2.0,
        fill: 3.0,
        tag: None,
        construction: false,
        stroke: None,
    };
    let flat = fl::flatten_feature(&f);
    assert_eq!(flat.len(), 2);
    let st = fl::stroked_pts(&f.pts, false, 10.0);
    assert_eq!(st.len(), 11, "a 100 ft line stroked every 10 ft: 101 points? 0..100 step 10 = 11");
    near(st[1].z, 1.0, 1e-12, "z interpolated along the grade");
    assert_eq!(fl::stroked_pts(&f.pts, false, 0.0).len(), 2, "interval 0 = flatten itself");
    let closed = cc_civil::featureline::Feature { closed: true, ..f.clone() };
    let flat = fl::flatten_feature(&closed);
    assert_eq!(flat.len(), 3, "a closed line ends back at its start");
}

#[test]
fn a_terrain_is_laid_into_the_proposed_surface() {
    use cc_civil::tin::{ZPt, build_surface};
    let mut pts = Vec::new();
    for i in 0..=10 {
        for j in 0..=10 {
            pts.push(ZPt { x: i as f64 * 20.0, y: j as f64 * 20.0, z: Some(100.0) });
        }
    }
    let s = build_surface(&pts, &[], None, 0.0).surface.expect("flat ground");
    let (fp, ff) = s.to_faces();
    let tin = json!({ "pts": fp.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>(),
        "faces": ff.iter().map(|f| json!([f[0], f[1], f[2]])).collect::<Vec<_>>() });
    let mut p = Project::new();
    p.state["units"] = json!("ft");
    p.state["display"] = json!({ "interval": 1 });
    p.set_tin("ground", tin, None);
    let sq = json!({ "id": "f1", "name": "Pad square", "closed": true, "use": "off",
        "pts": [{ "x": 0, "y": 0, "z": 105 }, { "x": 100, "y": 0, "z": 105 }, { "x": 100, "y": 100, "z": 105 }, { "x": 0, "y": 100, "z": 105 }] });
    let diag = json!({ "id": "f2", "name": "Diagonal", "closed": false, "use": "off",
        "pts": [{ "x": 0, "y": 0, "z": 105 }, { "x": 100, "y": 100, "z": 105 }] });
    p.change("lines", &mut |s: &mut Value| {
        s["features"] = json!([sq, diag]);
    });
    assert!(p.graded().surface.is_none(), "feature lines drawn only: no proposed surface yet");
    p.change("terrain", &mut |s: &mut Value| {
        s["terrains"] =
            json!([{ "id": "tn1", "name": "Pad top", "on": true, "view3d": true, "features": ["f2"], "points": [], "boundary": "f1", "holes": [] }]);
    });
    let g = p.graded();
    let gs = g.surface.as_ref().expect("a proposed surface");
    assert_eq!(g.items.len(), 1, "one grading item");
    assert_eq!(g.items[0].kind, "terrain");
    assert_eq!(g.items[0].id, json!("tn1"));
    assert!(g.items[0].problems.is_empty(), "{:?}", g.items[0].problems);
    near(gs.elevation_at(50.0, 30.0, 1e-9).unwrap_or(f64::NAN), 105.0, 1e-9, "inside the terrain: 105");
    near(gs.elevation_at(150.0, 150.0, 1e-9).unwrap_or(f64::NAN), 100.0, 1e-9, "outside it: the ground, 100");
    near(gs.elevation_at(100.0, 50.0, 1e-9).unwrap_or(f64::NAN), 105.0, 1e-9, "on its edge: the boundary line's elevation");
    let v = p.volumes(0.0).expect("volumes");
    near(v["fill"].as_f64().unwrap_or(0.0), 5.0 * 10000.0, 5.0 * 10000.0 * 0.02, "fill: 5 × 10,000 within 2 %");
    near(v["cut"].as_f64().unwrap_or(0.0), 0.0, 1e-6, "no cut");
    let item = v["items"].as_array().and_then(|a| a.first()).cloned().unwrap_or(Value::Null);
    assert_eq!(item["id"], json!("tn1"), "the volume per item names the terrain");
    let views = p.terrain_views3d();
    assert_eq!(views.len(), 1, "the terrain is shown in 3D on its own");
    assert!(
        views[0]["surface"].is_object() && views[0]["contours"].is_array(),
        "with its surface and its contours list (a flat terrain has none)"
    );
    let tris = p.terrain_triangle_items("eg");
    assert!(!tris.is_empty(), "the terrain's triangle edges as plan items");
    assert!(
        tris.iter()
            .all(|t| t["layer"] == json!("C-TOPO-TINN") && t["kind"] == json!("poly") && t["pts"].as_array().map(Vec::len) == Some(2))
    );
    assert!(p.terrain_triangle_items("fg").is_empty(), "with the proposed surface shown the design terrain is already in it");
}

#[test]
fn an_existing_use_terrain_is_laid_into_the_existing_ground() {
    let mut pts = Vec::new();
    let mut n = 1usize;
    for j in 0..=20 {
        for i in 0..=20 {
            pts.push(Pt { n: n.to_string(), x: i as f64 * 10.0, y: j as f64 * 10.0, z: Some(100.0), d: "GR".into(), blk: None });
            n += 1;
        }
    }
    let mut p = Project::new();
    p.state["units"] = json!("ft");
    p.set_points(pts, "flat.csv");
    p.change("boundary line", &mut |s: &mut Value| {
        s["features"] = json!([{ "id": "f1", "name": "Existing top", "closed": true, "use": "off",
            "pts": [{ "x": 0, "y": 0, "z": 105 }, { "x": 100, "y": 0, "z": 105 }, { "x": 100, "y": 100, "z": 105 }, { "x": 0, "y": 100, "z": 105 }] }]);
    });
    let e0 = p.eg().surface.as_ref().and_then(|s| s.elevation_at(50.0, 50.0, 1e-9)).unwrap_or(f64::NAN);
    near(e0, 100.0, 1e-9, "the existing ground before the terrain: 100");
    p.change("existing terrain", &mut |s: &mut Value| {
        s["terrains"] = json!([{ "id": "tn1", "name": "Existing top", "on": true, "use": "existing", "features": [], "points": [], "boundary": "f1", "holes": [] }]);
    });
    let eg = p.eg();
    let s = eg.surface.as_ref().expect("existing ground");
    near(s.elevation_at(50.0, 50.0, 1e-9).unwrap_or(f64::NAN), 105.0, 1e-9, "inside the existing-use terrain: 105");
    near(s.elevation_at(150.0, 150.0, 1e-9).unwrap_or(f64::NAN), 100.0, 1e-9, "outside it: the ground, 100");
    near(s.elevation_at(100.0, 50.0, 1e-9).unwrap_or(f64::NAN), 105.0, 1e-9, "on its edge: 105");
    assert!(p.graded().items.is_empty(), "an existing-use terrain is not a design item");
    // the same terrain with use design goes to the proposed surface instead
    p.change("design terrain", &mut |s: &mut Value| {
        s["terrains"][0]["use"] = json!("design");
    });
    near(
        p.eg().surface.as_ref().and_then(|s| s.elevation_at(50.0, 50.0, 1e-9)).unwrap_or(f64::NAN),
        100.0,
        1e-9,
        "the existing ground is back to 100",
    );
    let g = p.graded();
    assert_eq!(g.items.len(), 1);
    assert_eq!(g.items[0].kind, "terrain");
    near(
        g.surface.as_ref().and_then(|s| s.elevation_at(50.0, 50.0, 1e-9)).unwrap_or(f64::NAN),
        105.0,
        1e-9,
        "the design terrain is in the proposed surface",
    );
    // a terrain off is in neither
    p.change("off", &mut |s: &mut Value| {
        s["terrains"][0]["use"] = json!("existing");
        s["terrains"][0]["on"] = json!(false);
    });
    near(
        p.eg().surface.as_ref().and_then(|s| s.elevation_at(50.0, 50.0, 1e-9)).unwrap_or(f64::NAN),
        100.0,
        1e-9,
        "an off terrain changes nothing",
    );
}

#[test]
fn a_terrain_hole_keeps_the_old_ground_inside_it() {
    use cc_civil::tin::{ZPt, build_surface};
    let mut pts = Vec::new();
    for j in 0..=20 {
        for i in 0..=20 {
            pts.push(ZPt { x: i as f64 * 10.0, y: j as f64 * 10.0, z: Some(100.0) });
        }
    }
    let s = build_surface(&pts, &[], None, 0.0).surface.expect("flat ground");
    let (fp, ff) = s.to_faces();
    let tin = json!({ "pts": fp.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>(),
        "faces": ff.iter().map(|f| json!([f[0], f[1], f[2]])).collect::<Vec<_>>() });
    let mut p = Project::new();
    p.state["units"] = json!("ft");
    p.set_tin("ground", tin, None);
    let sq = json!({ "id": "f1", "name": "Pad square", "closed": true, "use": "off",
        "pts": [{ "x": 0, "y": 0, "z": 105 }, { "x": 100, "y": 0, "z": 105 }, { "x": 100, "y": 100, "z": 105 }, { "x": 0, "y": 100, "z": 105 }] });
    let hole = json!({ "id": "f2", "name": "Opening", "closed": true, "use": "off",
        "pts": [{ "x": 20, "y": 20, "z": 105 }, { "x": 40, "y": 20, "z": 105 }, { "x": 40, "y": 40, "z": 105 }, { "x": 20, "y": 40, "z": 105 }] });
    p.change("lines", &mut |s: &mut Value| {
        s["features"] = json!([sq, hole]);
    });
    p.change("terrain", &mut |s: &mut Value| {
        s["terrains"] = json!([{ "id": "tn1", "name": "Pad with opening", "on": true, "features": [], "points": [], "boundary": "f1", "holes": ["f2"] }]);
    });
    let g = p.graded();
    let gs = g.surface.as_ref().expect("a graded surface");
    assert_eq!(g.items.len(), 1);
    assert!(g.items[0].problems.is_empty(), "{:?}", g.items[0].problems);
    near(gs.elevation_at(60.0, 50.0, 1e-9).unwrap_or(f64::NAN), 105.0, 1e-9, "inside the terrain, outside the opening: 105");
    near(gs.elevation_at(30.0, 30.0, 1e-9).unwrap_or(f64::NAN), 100.0, 1e-9, "inside the opening the old ground stays: 100");
    near(gs.elevation_at(49.0, 30.0, 1e-9).unwrap_or(f64::NAN), 105.0, 1e-9, "just outside the opening: 105");
    near(gs.elevation_at(150.0, 150.0, 1e-9).unwrap_or(f64::NAN), 100.0, 1e-9, "outside the terrain: 100");
}

#[test]
fn a_terrain_from_a_pad_and_the_terrains_only_mode() {
    // test-civilcraft-terrains-1203.mjs § A terrain from a pad / Terrains only: flat ground z = 100, a pad at z = 110,
    // cut 2:1, fill 3:1; its terrain follows the pad, its daylights and its edits.
    let mut p = Project::new();
    p.state["units"] = json!("ft");
    let mut pts = Vec::new();
    let mut n = 1usize;
    for i in 0..=20 {
        for j in 0..=16 {
            pts.push(Pt { n: n.to_string(), x: i as f64 * 10.0, y: j as f64 * 10.0, z: Some(100.0), d: "G".into(), blk: None });
            n += 1;
        }
    }
    p.set_points(pts, "ground");
    let pad = |id: &str, name: &str, x0: f64, y0: f64, x1: f64, y1: f64, z: f64| {
        json!({ "id": id, "name": name, "z": z, "cut": 2, "fill": 3,
            "pts": [{ "x": x0, "y": y0, "z": z }, { "x": x1, "y": y0, "z": z }, { "x": x1, "y": y1, "z": z }, { "x": x0, "y": y1, "z": z }] })
    };
    p.change("pad", &mut |s: &mut Value| {
        s["pads"] = json!([pad("pd1", "Pad A", 40.0, 40.0, 80.0, 80.0, 110.0)]);
    });
    assert!(
        p.design_objects().iter().any(|o| o["kind"] == json!("pad") && o["id"] == json!("pd1") && o["name"] == json!("Pad A")),
        "the pad is a design object"
    );
    p.change("terrain", &mut |s: &mut Value| {
        s["terrains"] = json!([{ "id": "tn1", "name": "Pad A", "on": true, "features": [], "points": [], "boundary": null, "holes": [],
            "objects": [{ "kind": "pad", "id": "pd1" }] }]);
    });
    let tn = p.state["terrains"][0].clone();
    let b = p.terrain_built(&tn);
    let s = b.surface.as_ref().expect("the terrain has a surface");
    assert!(b.problems.is_empty(), "{:?}", b.problems);
    let z = |x: f64, y: f64| s.elevation_at(x, y, 1e-9);
    near(z(60.0, 60.0).unwrap_or(f64::NAN), 110.0, 1e-6, "top: 110 at the centre");
    near(z(25.0, 60.0).unwrap_or(f64::NAN), 105.0, 1e-6, "side slope 3:1: 105 half way down (25, 60)");
    near(z(60.0, 25.0).unwrap_or(f64::NAN), 105.0, 1e-6, "the same on the south side (60, 25)");
    near(z(10.0, 60.0).unwrap_or(f64::NAN), 100.0, 1e-6, "daylight line: 100 at (10, 60)");
    assert!(z(5.0, 60.0).is_none() && z(150.0, 150.0).is_none(), "nothing outside the daylight line");
    let area = b.stats.as_ref().and_then(|s| s["area2d"].as_f64()).unwrap_or(0.0);
    assert!(
        area > 1600.0 + 4.0 * 40.0 * 30.0 - 1e-6 && area <= 10000.0 + 1e-6,
        "plan area = top 1,600 + 4 sides 4,800 + rounded corners: {area}"
    );
    assert!(b.counts_features > 0, "its figures come from the object (breaklines counted)");
    // design-objects mode: a terrain of one object only is not laid in a second time
    let before = p.graded();
    assert!(!before.items.iter().any(|i| i.id == json!("tn1")), "no grading item for a terrain of one object in this mode");
    near(
        p.graded().surface.as_ref().and_then(|s| s.elevation_at(60.0, 60.0, 1e-9)).unwrap_or(f64::NAN),
        110.0,
        1e-6,
        "the pad itself grades the centre to 110",
    );
    // it follows every edit of the pad, and the undo
    p.change("lift", &mut |s: &mut Value| {
        s["pads"][0]["z"] = json!(112);
        for i in 0..4 {
            s["pads"][0]["pts"][i]["z"] = json!(112);
        }
    });
    let tn = p.state["terrains"][0].clone();
    near(
        p.terrain_built(&tn).surface.as_ref().and_then(|s| s.elevation_at(60.0, 60.0, 1e-9)).unwrap_or(f64::NAN),
        112.0,
        1e-6,
        "lift the pad to 112: the terrain reads 112",
    );
    p.undo();
    let tn = p.state["terrains"][0].clone();
    near(
        p.terrain_built(&tn).surface.as_ref().and_then(|s| s.elevation_at(60.0, 60.0, 1e-9)).unwrap_or(f64::NAN),
        110.0,
        1e-6,
        "undo: 110 again",
    );
    assert_eq!(p.terrains_of_object("pad", "pd1").len(), 1, "terrainsOfObject finds it");
    // terrains only: the proposed surface is made of the terrains on; the pad item is kept (worked out) but not laid in
    p.change("mode", &mut |s: &mut Value| {
        s["proposedFrom"] = json!("terrains");
    });
    let g = p.graded();
    let gs = g.surface.as_ref().expect("proposed surface");
    near(gs.elevation_at(60.0, 60.0, 1e-9).unwrap_or(f64::NAN), 110.0, 1e-6, "through its terrain: 110");
    near(gs.elevation_at(25.0, 60.0, 1e-9).unwrap_or(f64::NAN), 105.0, 1e-6, "105");
    near(gs.elevation_at(150.0, 100.0, 1e-9).unwrap_or(f64::NAN), 100.0, 1e-6, "ground 100 beyond");
    assert!(g.items.iter().any(|i| i.id == json!("pd1")), "the pad still works out its own figures (item kept)");
    assert!(
        g.items.iter().any(|i| i.id == json!("tn1") && i.kind == "terrain"),
        "the terrain is the grading item: {:?}",
        g.items.iter().map(|i| (&i.kind, i.id.clone())).collect::<Vec<_>>()
    );
    assert!(p.objects_outside_terrains().is_empty(), "no object outside a terrain");
    p.change("off", &mut |s: &mut Value| {
        s["terrains"][0]["on"] = json!(false);
    });
    near(
        p.graded()
            .surface
            .as_ref()
            .and_then(|s| s.elevation_at(60.0, 60.0, 1e-9))
            .or_else(|| p.eg().surface.as_ref().and_then(|s| s.elevation_at(60.0, 60.0, 1e-9)))
            .unwrap_or(f64::NAN),
        100.0,
        1e-6,
        "terrain off: the ground (100) shows again",
    );
    assert_eq!(
        p.objects_outside_terrains().iter().filter_map(|o| o["id"].as_str()).collect::<Vec<_>>(),
        vec!["pd1"],
        "the pad is outside every terrain"
    );
    p.change("back", &mut |s: &mut Value| {
        s.as_object_mut().map(|o| o.shift_remove("proposedFrom"));
    });
    let g2 = p.graded();
    assert!(g2.items.iter().any(|i| i.id == json!("pd1")), "back to design objects the pad is graded again");
    // saved and reopened: the setting and the terrain's object are kept; bad data cleaned
    p.change("mode", &mut |s: &mut Value| {
        s["proposedFrom"] = json!("terrains");
        s["terrains"][0]["on"] = json!(true);
    });
    let (mut q, _) = Project::from_json(&p.to_json()).expect("reopen");
    assert_eq!(q.state["proposedFrom"], json!("terrains"));
    assert_eq!(q.state["terrains"][0]["objects"][0]["id"], json!("pd1"), "the terrain's object is kept");
    near(
        q.graded().surface.as_ref().and_then(|s| s.elevation_at(60.0, 60.0, 1e-9)).unwrap_or(f64::NAN),
        110.0,
        1e-6,
        "reopened it reads the same (110)",
    );
    let mut old = Project::new();
    old.state["units"] = json!("ft");
    assert!(old.to_json().get("proposedFrom").is_none(), "an old project writes no new key");
    let bad_json = json!({ "format": "civilcraft-project", "version": 1, "name": "x", "units": "ft", "points": [], "proposedFrom": "junk",
        "terrains": [{ "id": "tn1", "name": "x", "objects": [{ "kind": "pad", "id": "<b>" }, { "kind": "nope", "id": "pd1" }, { "kind": "pad", "id": "pd1" }, 5] }] });
    let (b, _) = Project::from_json(&bad_json).expect("open");
    assert!(b.state.get("proposedFrom").is_none(), "a bad setting is dropped");
    assert_eq!(b.state["terrains"][0]["objects"], json!([{ "kind": "pad", "id": "pd1" }]), "bad objects dropped, the good one kept");
}

#[test]
fn a_terrain_made_of_two_pads_and_the_object_filter() {
    use cc_civil::terrain_filters as tf;
    let mut p = Project::new();
    p.state["units"] = json!("ft");
    let mut pts = Vec::new();
    let mut n = 1usize;
    for i in 0..=20 {
        for j in 0..=16 {
            pts.push(Pt { n: n.to_string(), x: i as f64 * 10.0, y: j as f64 * 10.0, z: Some(100.0), d: "G".into(), blk: None });
            n += 1;
        }
    }
    p.set_points(pts, "ground");
    let pad = |id: &str, name: &str, x0: f64, y0: f64, x1: f64, y1: f64, z: f64| {
        json!({ "id": id, "name": name, "z": z, "cut": 2, "fill": 3,
            "pts": [{ "x": x0, "y": y0, "z": z }, { "x": x1, "y": y0, "z": z }, { "x": x1, "y": y1, "z": z }, { "x": x0, "y": y1, "z": z }] })
    };
    p.change("pads", &mut |s: &mut Value| {
        s["pads"] = json!([pad("pd1", "Pad A", 40.0, 40.0, 80.0, 80.0, 110.0), pad("pd2", "Pad B", 120.0, 100.0, 150.0, 130.0, 108.0)]);
        s["terrains"] = json!([{ "id": "tn1", "name": "T", "on": true, "features": [], "points": [], "boundary": null, "holes": [], "filters": [] }]);
        s["terrainFilters"] = json!([{ "id": "tf1", "name": "Pad A", "match": tf::clean_match(Some(&json!({ "object": { "kind": "pad", "name": "Pad A", "exact": true } }))) }]);
    });
    let objs = p.design_objects();
    assert_eq!(
        tf::matching_objects(&p.state["terrainFilters"][0]["match"], &objs).iter().filter_map(|o| o["id"].as_str()).collect::<Vec<_>>(),
        vec!["pd1"],
        "exact name picks Pad A and not Pad B"
    );
    assert_eq!(
        tf::matching_objects(&tf::clean_match(Some(&json!({ "object": { "kind": "pad", "name": "pad" } }))), &objs).len(),
        2,
        "contains \"pad\" picks both pads, any case"
    );
    assert_eq!(
        tf::matching_objects(&tf::clean_match(Some(&json!({ "object": { "kind": "group", "name": "" } }))), &objs).len(),
        0,
        "kind group picks none here"
    );
    let mut state = p.state.clone();
    let r = tf::add_by_filters(&mut state, "tn1", &["tf1".to_string()], &objs);
    assert_eq!(r["added"].as_array().map(Vec::len), Some(1), "the filter adds the pad");
    assert_eq!(state["terrains"][0]["objects"].as_array().map(Vec::len), Some(1));
    assert_eq!(state["terrains"][0]["filters"], json!(["tf1"]), "and remembers the filter");
    p.state = state;
    let tn = p.state["terrains"][0].clone();
    let b = p.terrain_built(&tn);
    near(
        b.surface.as_ref().and_then(|s| s.elevation_at(60.0, 60.0, 1e-9)).unwrap_or(f64::NAN),
        110.0,
        1e-6,
        "the terrain now holds the pad (110)",
    );
    // widen the filter and Update: picks up the pad made since
    p.change("wide", &mut |s: &mut Value| {
        s["terrainFilters"][0]["match"] = tf::clean_match(Some(&json!({ "object": { "kind": "pad", "name": "Pad" } })));
    });
    let objs = p.design_objects();
    let mut state = p.state.clone();
    let r = tf::update_terrain(&mut state, "tn1", &objs);
    assert_eq!(r["added"].as_array().map(Vec::len), Some(1), "Update adds the second pad");
    assert_eq!(state["terrains"][0]["objects"].as_array().map(Vec::len), Some(2));
    p.state = state;
    let tn = p.state["terrains"][0].clone();
    let b = p.terrain_built(&tn);
    assert_eq!(b.parts.len(), 2, "two pads in one terrain: two parts");
    let s = b.surface.as_ref().expect("joined surface");
    near(s.elevation_at(60.0, 60.0, 1e-9).unwrap_or(f64::NAN), 110.0, 1e-6, "first pad 110");
    near(s.elevation_at(135.0, 115.0, 1e-9).unwrap_or(f64::NAN), 108.0, 1e-6, "second pad 108");
    // terrains only: both parts are laid in, with the ground between
    p.change("mode", &mut |s: &mut Value| {
        s["proposedFrom"] = json!("terrains");
    });
    let g = p.graded();
    let gs = g.surface.as_ref().expect("proposed surface");
    near(gs.elevation_at(135.0, 115.0, 1e-9).unwrap_or(f64::NAN), 108.0, 1e-6, "second part laid in");
    near(gs.elevation_at(60.0, 60.0, 1e-9).unwrap_or(f64::NAN), 110.0, 1e-6, "first part laid in");
    near(gs.elevation_at(180.0, 20.0, 1e-9).unwrap_or(f64::NAN), 100.0, 1e-6, "ground between");
    assert_eq!(g.extra_regions.len(), 1, "the second piece's region is kept with its owner item");
    assert_eq!(g.extra_regions[0].0, g.items.iter().position(|i| i.id == json!("tn1")).unwrap_or(usize::MAX));
    let extra = &g.extra_regions[0].1;
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for q in extra {
        x0 = x0.min(q.x);
        y0 = y0.min(q.y);
        x1 = x1.max(q.x);
        y1 = y1.max(q.y);
    }
    assert!(x0 <= 135.0 && x1 >= 135.0 && y0 <= 115.0 && y1 >= 115.0, "the extra region covers the second pad");
    assert_eq!(g.all_regions().len(), 2, "both pieces are in the regions for volume and sections");
    let v = p.volumes(0.5).expect("volumes over both parts");
    let items = v.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    let tn_item = items.iter().find(|it| it.get("id") == Some(&json!("tn1"))).cloned().unwrap_or(Value::Null);
    assert!(tn_item.get("fill").and_then(Value::as_f64).unwrap_or(0.0) > 0.0, "the terrain's per-item volume covers its pieces");
}

#[test]
fn a_terrain_from_a_corridor() {
    // test-civilcraft-terrains-1203.mjs § A terrain from a corridor: flat ground z = 100, a straight alignment at 103
    // with a 3.5 lane, 1 shoulder, 2:1 cut / 3:1 fill, step 5.
    let mut p = Project::new();
    p.state["units"] = json!("ft");
    let mut pts = Vec::new();
    let mut n = 1usize;
    for i in 0..=20 {
        for j in 0..=16 {
            pts.push(Pt { n: n.to_string(), x: i as f64 * 10.0, y: j as f64 * 10.0, z: Some(100.0), d: "G".into(), blk: None });
            n += 1;
        }
    }
    p.set_points(pts, "ground");
    p.change("alignment", &mut |s: &mut Value| {
        s["alignments"] = json!([{ "id": "a1", "name": "Main", "start": 0,
            "pis": [{ "x": 20, "y": 80, "r": 0 }, { "x": 180, "y": 80, "r": 0 }],
            "pvis": [{ "sta": 0, "z": 103, "L": 0 }, { "sta": 160, "z": 103, "L": 0 }],
            "corridor": { "on": true, "lane": 3.5, "laneSlope": 0.02, "shoulder": 1, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 5 } }]);
    });
    let ob = p.design_objects();
    let cor = ob.iter().find(|o| o["kind"] == json!("corridor")).cloned().unwrap_or(Value::Null);
    assert_eq!(cor["id"], json!("a1"), "the corridor is a design object");
    assert_eq!(cor["name"], json!("Main"), "named after its alignment");
    let g0 = p.graded();
    let zr = g0.surface.as_ref().and_then(|s| s.elevation_at(100.0, 80.0, 1e-9)).unwrap_or(f64::NAN);
    let zs = g0.surface.as_ref().and_then(|s| s.elevation_at(100.0, 84.5, 1e-9)).unwrap_or(f64::NAN);
    near(zr, 103.0, 1e-6, "the proposed surface reads 103 on the centreline");
    p.change("terrain", &mut |s: &mut Value| {
        s["terrains"] = json!([{ "id": "tn1", "name": "Main", "on": true, "features": [], "points": [], "boundary": null, "holes": [],
            "objects": [{ "kind": "corridor", "id": "a1" }] }]);
    });
    let tn = p.state["terrains"][0].clone();
    let b = p.terrain_built(&tn);
    let s = b.surface.as_ref().expect("the corridor's terrain has a surface");
    assert!(b.problems.is_empty(), "{:?}", b.problems);
    near(
        s.elevation_at(100.0, 80.0, 1e-9).unwrap_or(f64::NAN),
        zr,
        1e-6,
        "on the centreline it reads the design level 103, as the proposed surface does",
    );
    near(s.elevation_at(100.0, 80.0, 1e-9).unwrap_or(f64::NAN), 103.0, 1e-6, "103");
    near(
        s.elevation_at(100.0, 84.5, 1e-9).unwrap_or(f64::NAN),
        zs,
        0.03,
        "on the shoulder it reads what the proposed surface reads, within 0.03",
    );
    let w = b.stats.as_ref().and_then(|s| s["area2d"].as_f64()).unwrap_or(0.0);
    assert!(w > 120.0 * 7.0 && w < 200.0 * 40.0, "its plan area is the road and its side slopes: {w}");
    // terrains only: the corridor is in through its terrain; its grading item is kept
    p.change("mode", &mut |s: &mut Value| {
        s["proposedFrom"] = json!("terrains");
    });
    let g = p.graded();
    let gs = g.surface.as_ref().expect("proposed surface");
    near(gs.elevation_at(100.0, 80.0, 1e-9).unwrap_or(f64::NAN), 103.0, 1e-6, "the corridor is in through its terrain (103)");
    near(gs.elevation_at(100.0, 140.0, 1e-9).unwrap_or(f64::NAN), 100.0, 1e-6, "ground 100 away from it");
    assert!(g.items.iter().any(|i| i.kind == "corridor" && i.id == json!("a1")), "its corridor item is still worked out");
    p.change("off", &mut |s: &mut Value| {
        s["terrains"][0]["on"] = json!(false);
    });
    let g2 = p.graded();
    let z_after = g2
        .surface
        .as_ref()
        .and_then(|s| s.elevation_at(100.0, 80.0, 1e-9))
        .or_else(|| p.eg().surface.as_ref().and_then(|s| s.elevation_at(100.0, 80.0, 1e-9)))
        .unwrap_or(f64::NAN);
    near(z_after, 100.0, 1e-6, "terrain off: the road is not in the proposed surface (ground 100)");
}
