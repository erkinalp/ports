//! The grading / project side of `surface-merge.js` (0.12 #2167) against the frozen 0.14.0 test
//! `tests/bin/test-civilcraft-merge.mjs`: merge order, clip boundaries on grading items, the ownership of volumes,
//! what is still drawn (`shown`), and the `merge` key in the project file.

use cc_civil::js::J;
use cc_civil::points::Pt;
use cc_civil::project::{Project, js_stringify};
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!(a.is_finite() && b.is_finite() && (a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
const FAN: f64 = 9.0 * 0.5 * 16.0 * 0.17364817766693033 * 2.0 / 3.0; // 9 x ½ x 4² x sin 10°, a pyramid 2 high / 3
fn sq_pts(x0: f64, y0: f64, x1: f64, y1: f64) -> Value {
    json!([{ "x": x0, "y": y0 }, { "x": x1, "y": y0 }, { "x": x1, "y": y1 }, { "x": x0, "y": y1 }])
}
fn pad(id: &str, name: &str, x0: f64, y0: f64, x1: f64, y1: f64, z: f64) -> Value {
    json!({ "id": id, "name": name, "pts": sq_pts(x0, y0, x1, y1), "z": z, "cut": 2.0, "fill": 2.0 })
}
fn site() -> Project {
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
    p
}
fn z_at(p: &mut Project, x: f64, y: f64) -> f64 {
    p.graded().surface.as_ref().and_then(|s| s.z_at(x, y)).unwrap_or(f64::NAN)
}
fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn row_of<'a>(v: &'a Value, id: &str) -> Option<&'a Value> {
    v.get("items").and_then(Value::as_array)?.iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id))
}
fn sum_items(v: &Value, k: &str) -> f64 {
    v.get("items").and_then(Value::as_array).map(|a| a.iter().map(|x| num(x, k)).sum()).unwrap_or(f64::NAN)
}
fn item(p: &mut Project, id: &str) -> Value {
    let g = p.graded();
    g.items.iter().find(|x| x.id.as_str() == Some(id)).map(|x| x.j()).unwrap_or(Value::Null)
}
fn point_in_region(x: f64, y: f64, region: &Value) -> bool {
    let pts: Vec<cc_civil::geo::P3> = region
        .as_array()
        .map(|a| a.iter().map(|p| cc_civil::geo::P3 { x: num(p, "x"), y: num(p, "y"), z: num(p, "z") }).collect())
        .unwrap_or_default();
    cc_civil::tin::point_in_poly(x, y, &pts)
}

#[test]
fn one_pad_and_two_pads_by_hand() {
    let mut p = site();
    p.change("pad", &mut |s: &mut Value| {
        if let Some(a) = s["pads"].as_array_mut() {
            a.push(pad("p1", "A", 40.0, 40.0, 80.0, 80.0, 102.0));
        }
    });
    let v = p.volumes(0.5).expect("volumes");
    let hand = 3200.0 + 640.0 + 4.0 * FAN;
    near(num(&v, "fill"), hand, 1.5, "fill by hand");
    near(num(&v, "cut"), 0.0, 1e-9, "no cut");
    assert_eq!(v["items"].as_array().map(Vec::len), Some(1));
    near(num(&v["items"][0], "fill"), num(&v, "fill"), 1e-9, "its row is the total");
    assert!(item(&mut p, "p1").get("shown").is_none(), "nothing overlaps it: nothing is hidden");

    // Two pads that overlap
    let mut p = site();
    p.change("pads", &mut |s: &mut Value| {
        if let Some(a) = s["pads"].as_array_mut() {
            a.push(pad("p1", "A", 40.0, 40.0, 80.0, 80.0, 102.0));
            a.push(pad("p2", "B", 70.0, 40.0, 110.0, 80.0, 104.0));
        }
    });
    near(z_at(&mut p, 75.0, 60.0), 104.0, 1e-6, "no order: the later pad (B, 104) is on top");
    let v = p.volumes(0.5).expect("volumes");
    near(sum_items(&v, "fill"), num(&v, "fill"), 1e-6, "the rows add up (shared ground counted once)");
    near(sum_items(&v, "cut"), num(&v, "cut"), 1e-6, "the rows add up (cut)");
    near(sum_items(&v, "area"), num(&v, "area"), 1e-6, "and so do the plan areas");
    let row_a = row_of(&v, "p1").cloned().expect("A row");
    let row_b = row_of(&v, "p2").cloned().expect("B row");
    assert!(
        num(&row_b, "fill") > 6400.0 && row_a.get("under") == Some(&Value::Bool(true)) && row_b.get("under").is_none(),
        "B owns all of its outline; A lies under it"
    );
    let a = item(&mut p, "p1");
    let b_item = item(&mut p, "p2");
    let b_region = b_item["region"].clone();
    let a_shown = a.get("shown").cloned().unwrap_or(Value::Null);
    assert!(a_shown["daylight"].as_array().is_some_and(|r| !r.is_empty()), "A's daylight line is drawn where it is not under B");
    for run in a_shown["daylight"].as_array().cloned().unwrap_or_default() {
        let pts = run.as_array().cloned().unwrap_or_default();
        for i in 1..pts.len() {
            let mx = (num(&pts[i], "x") + num(&pts[i - 1], "x")) / 2.0;
            let my = (num(&pts[i], "y") + num(&pts[i - 1], "y")) / 2.0;
            assert!(!point_in_region(mx, my, &b_region), "no piece of A's daylight line lies inside B's outline");
        }
    }
    let a_rays = a["rays"].as_array().cloned().unwrap_or_default().len();
    let shown_rays = a_shown["rays"].as_array().cloned().unwrap_or_default();
    assert!(shown_rays.len() < a_rays, "A's slope lines under B are not drawn ({} of {a_rays})", shown_rays.len());
    for r in &shown_rays {
        let mx = (num(r, "x0") + num(r, "x")) / 2.0;
        let my = (num(r, "y0") + num(r, "y")) / 2.0;
        assert!(!point_in_region(mx, my, &b_region), "a slope line of A is not drawn under B");
    }
    assert!(b_item.get("shown").is_none(), "B is on top: all of it is drawn");
    // order: A = 1 puts A on top
    p.change("order", &mut |s: &mut Value| {
        s["merge"] = json!({ "order": { "p1": 1 }, "clips": [] });
    });
    near(z_at(&mut p, 75.0, 60.0), 102.0, 1e-6, "order A = 1: A (102) is on top there now");
    let g = p.graded();
    let ids: Vec<String> = g.items.iter().map(|x| x.id.as_str().unwrap_or("").to_string()).collect();
    assert_eq!(ids.join(","), "p2,p1", "graded lowest first: B, then A");
    let v = p.volumes(0.5).expect("volumes");
    near(sum_items(&v, "fill"), num(&v, "fill"), 1e-6, "the rows still add up");
    let a2 = row_of(&v, "p1").cloned().expect("A row");
    assert!(
        num(&a2, "fill") >= 3200.0 - 1e-6 && a2.get("under").is_none() && item(&mut p, "p2").get("shown").is_some(),
        "A owns its outline; now B has hidden parts"
    );
    near(z_at(&mut p, 82.0, 60.0), 103.0, 1e-6, "A's side slope climbs into B's fill at 2:1");
    p.undo();
    near(z_at(&mut p, 85.0, 60.0), 104.0, 1e-6, "undo: B is on top again");
    assert!(p.state.get("merge").is_none(), "undo takes the merge record back out");
}

#[test]
fn a_clip_boundary_cut_out_of_a_pad() {
    let mut p = site();
    p.change("pad", &mut |s: &mut Value| {
        if let Some(a) = s["pads"].as_array_mut() {
            a.push(pad("p1", "A", 40.0, 40.0, 80.0, 80.0, 102.0));
        }
        if let Some(a) = s["parcels"].as_array_mut() {
            a.push(json!({ "id": "r1", "name": "Structure", "pts": sq_pts(60.0, 60.0, 100.0, 100.0) }));
        }
    });
    p.change("clip", &mut |s: &mut Value| {
        s["merge"] = json!({ "order": {}, "clips": [{ "id": "cl1", "name": "Structure", "shape": { "kind": "parcel", "id": "r1" }, "mode": "out", "targets": null }] });
    });
    let a = item(&mut p, "p1");
    assert!(a["problems"].as_array().is_some_and(|p| p.is_empty()) && a.get("clip").is_some(), "the pad is graded and clipped");
    let clip = a["clip"].clone();
    near(num(&clip, "before"), 48.0 * 48.0 - 4.0 * (16.0 - 12.5027), 0.01, "its outline before the clip");
    near(z_at(&mut p, 55.0, 55.0), 102.0, 1e-6, "inside what is left the pad is at 102");
    near(z_at(&mut p, 50.0, 70.0), 102.0, 1e-6, "inside what is left the pad is at 102");
    near(z_at(&mut p, 70.0, 70.0), 100.0, 1e-6, "inside the clip shape the ground is as it was");
    near(z_at(&mut p, 61.0, 82.0), 100.0, 1e-6, "the top slope is cut away");
    near(z_at(&mut p, 82.0, 61.0), 100.0, 1e-6, "the right slope is cut away");
    near(z_at(&mut p, 59.9, 70.0), 102.0, 1e-6, "the surface steps at the clip edge: 102 at 0.1 inside");
    near(z_at(&mut p, 60.1, 70.0), 100.0, 1e-6, "100 at 0.1 outside");
    near(z_at(&mut p, 59.9, 82.0), 101.0, 1e-6, "the top slope is cut square at the edge");
    let v = p.volumes(0.5).expect("volumes");
    let hand = 2400.0 + 160.0 + 160.0 + 80.0 + 80.0 + 3.0 * FAN;
    near(num(&v, "fill"), hand, 1.5, "fill by hand");
    near(num(&v["items"][0], "fill"), num(&v, "fill"), 1e-9, "the row is the total");
    assert!(v["items"][0].get("clip").is_some(), "and says it is clipped");
    near(num(&clip, "after"), num(&clip, "before") - (400.0 + 160.0 + 12.5027), 0.01, "plan area left");
    assert_eq!(num(&clip, "parts"), 1.0, "one piece");
    assert_eq!(num(&clip, "holes"), 0.0, "no hole");
    let shown_a = a["shown"]["daylight"].as_array().cloned().unwrap_or_default();
    for run in shown_a {
        for q in run.as_array().cloned().unwrap_or_default() {
            assert!(!(num(&q, "x") > 60.01 && num(&q, "y") > 60.01), "the daylight line is drawn only round what is left");
        }
    }
    // moving the shape moves the clip (the shape is the parcel)
    p.change("move", &mut |s: &mut Value| {
        s["parcels"][0]["pts"] = sq_pts(70.0, 70.0, 100.0, 100.0);
    });
    near(z_at(&mut p, 65.0, 65.0), 102.0, 1e-6, "the parcel is edited: the clip follows it (in)");
    near(z_at(&mut p, 75.0, 75.0), 100.0, 1e-6, "the parcel is edited: the clip follows it (out)");
    let v2 = p.volumes(0.5).expect("volumes");
    let hand2 = (1600.0 - 100.0) * 2.0 + 160.0 + 160.0 + 120.0 + 120.0 + 3.0 * FAN;
    near(num(&v2, "fill"), hand2, 2.0, "fill after moving the shape");
    // the shape is deleted: the clip has nothing to cut with, the pad is whole
    p.change("gone", &mut |s: &mut Value| {
        s["parcels"] = json!([]);
    });
    near(num(&p.volumes(0.5).expect("volumes"), "fill"), 3200.0 + 640.0 + 4.0 * FAN, 1.5, "the parcel is deleted: the pad is whole again");
    assert!(item(&mut p, "p1").get("clip").is_none(), "and no clip is reported");
}

#[test]
fn a_hole_and_a_shape_to_build_inside() {
    // A hole: a clip shape wholly inside the pad
    let mut p = site();
    p.change("pad", &mut |s: &mut Value| {
        if let Some(a) = s["pads"].as_array_mut() {
            a.push(pad("p1", "A", 40.0, 40.0, 80.0, 80.0, 102.0));
        }
        if let Some(a) = s["features"].as_array_mut() {
            a.push(json!({ "id": "f1", "name": "Tank", "pts": sq_pts(55.0, 55.0, 65.0, 65.0), "closed": true, "use": "off", "daylight": false, "cut": 2.0, "fill": 2.0 }));
        }
    });
    // give the feature its z
    p.change("z", &mut |s: &mut Value| {
        if let Some(pts) = s["features"][0]["pts"].as_array_mut() {
            for q in pts {
                q["z"] = json!(100.0);
            }
        }
    });
    p.change("clip", &mut |s: &mut Value| {
        s["merge"] = json!({ "order": {}, "clips": [{ "id": "cl1", "name": "Tank", "shape": { "kind": "feature", "id": "f1" }, "mode": "out", "targets": ["p1"] }] });
    });
    let a = item(&mut p, "p1");
    let clip = a["clip"].clone();
    assert_eq!(num(&clip, "holes"), 1.0, "one hole");
    near(num(&clip, "before") - num(&clip, "after"), 100.0, 1e-6, "one hole of 10 x 10 = 100");
    near(z_at(&mut p, 60.0, 60.0), 100.0, 1e-6, "ground inside the hole");
    near(z_at(&mut p, 50.0, 60.0), 102.0, 1e-6, "the pad left of the hole");
    near(z_at(&mut p, 70.0, 60.0), 102.0, 1e-6, "the pad right of the hole");
    let region = a["region"].clone();
    assert!(!point_in_region(60.0, 60.0, &region), "the outline reads the hole as outside");
    assert!(point_in_region(50.0, 60.0, &region) && point_in_region(70.0, 60.0, &region), "all round the hole is inside");
    assert!(point_in_region(60.0, 50.0, &region) && point_in_region(60.0, 70.0, &region), "above and below the hole is inside");
    let v = p.volumes(0.5).expect("volumes");
    near(num(&v, "fill"), 3200.0 + 640.0 + 4.0 * FAN - 200.0, 1.5, "fill = the whole pad - 100 x 2");

    // Built only INSIDE a shape (a skewed cut), and clips that name their objects
    let mut p = site();
    p.change("pads", &mut |s: &mut Value| {
        if let Some(a) = s["pads"].as_array_mut() {
            a.push(pad("p1", "A", 40.0, 40.0, 80.0, 80.0, 102.0));
            a.push(pad("p2", "B", 120.0, 40.0, 160.0, 80.0, 102.0));
        }
        if let Some(a) = s["parcels"].as_array_mut() {
            a.push(json!({ "id": "r1", "name": "Skew", "pts": [{ "x": 45, "y": 45 }, { "x": 65, "y": 45 }, { "x": 75, "y": 75 }, { "x": 55, "y": 75 }] }));
        }
    });
    p.change("clip", &mut |s: &mut Value| {
        s["merge"] = json!({ "order": {}, "clips": [{ "id": "cl1", "name": "Skew", "shape": { "kind": "parcel", "id": "r1" }, "mode": "in", "targets": ["p1"] }] });
    });
    let a = item(&mut p, "p1");
    near(num(&a["clip"], "after"), 600.0, 1e-6, "what is left of A: the parallelogram, 20 x 30 = 600");
    near(z_at(&mut p, 60.0, 60.0), 102.0, 1e-6, "A stands inside the skew shape");
    near(z_at(&mut p, 54.0, 70.0), 102.0, 1e-6, "inside the skew left edge");
    near(z_at(&mut p, 52.5, 70.0), 100.0, 1e-6, "outside the skew left edge");
    near(z_at(&mut p, 74.0, 70.0), 100.0, 1e-6, "outside the skew right edge");
    near(z_at(&mut p, 42.0, 42.0), 100.0, 1e-6, "ground where the pad was");
    let v = p.volumes(0.1).expect("volumes");
    let row_a = row_of(&v, "p1").cloned().expect("A row");
    let row_b = row_of(&v, "p2").cloned().expect("B row");
    near(num(&row_a, "fill"), 1200.0, 3.0, "A: 600 x 2 = 1200");
    assert!(row_b.get("clip").is_none(), "B is not named by the clip: whole");
    near(num(&row_b, "fill"), 3200.0 + 640.0 + 4.0 * FAN, 1.5, "B's fill");
    near(num(&row_a, "fill") + num(&row_b, "fill"), num(&v, "fill"), 1e-6, "rows = total");
    // a clip that leaves nothing
    p.change("away", &mut |s: &mut Value| {
        s["parcels"][0]["pts"] = sq_pts(0.0, 100.0, 20.0, 120.0);
    });
    let g = p.graded();
    let a2 = g.items.iter().find(|x| x.id.as_str() == Some("p1")).map(|x| x.j()).unwrap_or(Value::Null);
    assert!(a2["region"].is_null(), "the shape misses the pad: no region");
    let clip2 = a2["clip"].clone();
    assert_eq!(num(&clip2, "after"), 0.0, "nothing left");
    near(z_at(&mut p, 60.0, 60.0), 100.0, 1e-6, "ground where the pad was");
    let v = p.volumes(0.5).expect("volumes");
    assert!(row_of(&v, "p1").is_none(), "it has no volume row");
}

#[test]
fn one_object_clips_another_and_a_skew_corridor() {
    let mut p = site();
    p.change("pads", &mut |s: &mut Value| {
        if let Some(a) = s["pads"].as_array_mut() {
            a.push(pad("p1", "A", 40.0, 40.0, 80.0, 80.0, 102.0));
            a.push(pad("p2", "B", 70.0, 40.0, 110.0, 80.0, 104.0));
        }
        s["merge"] = json!({ "order": { "p1": 1 }, "clips": [{ "id": "cl1", "name": "B keeps its top", "shape": { "kind": "pad", "id": "p2" }, "mode": "out", "targets": ["p1"] }] });
    });
    near(z_at(&mut p, 75.0, 60.0), 104.0, 1e-6, "A is on top, yet B (104) stands inside its own outline");
    near(z_at(&mut p, 60.0, 60.0), 102.0, 1e-6, "A (102) up to it");
    let a = item(&mut p, "p1");
    let clip = a["clip"].clone();
    assert!(num(&clip, "before") - num(&clip, "after") > 400.0, "A lost at least the 400 of its top inside B");
    assert!(item(&mut p, "p2").get("clip").is_none(), "B is not clipped by its own outline");
    let v = p.volumes(0.5).expect("volumes");
    near(sum_items(&v, "fill"), num(&v, "fill"), 1e-6, "rows = total");

    // A skewed end cut from a square corridor
    let mut p = site();
    p.change("road", &mut |s: &mut Value| {
        if let Some(a) = s["alignments"].as_array_mut() {
            a.push(json!({
                "id": "a1", "name": "Road", "start": 0,
                "pis": [{ "x": 10, "y": 120, "r": 0 }, { "x": 190, "y": 120, "r": 0 }],
                "pvis": [{ "sta": 0, "z": 101, "L": 0 }, { "sta": 180, "z": 101, "L": 0 }], "sampling": null,
                "corridor": { "on": true, "lane": 5, "laneSlope": 0, "shoulder": 0.001, "shoulderSlope": 0, "cut": 2, "fill": 2, "step": 10 }
            }));
        }
        if let Some(a) = s["parcels"].as_array_mut() {
            a.push(json!({ "id": "r1", "name": "Skew end", "pts": [{ "x": 0, "y": 100 }, { "x": 90, "y": 100 }, { "x": 110, "y": 140 }, { "x": 0, "y": 140 }] }));
        }
    });
    let whole = num(&p.volumes(0.25).expect("volumes"), "fill");
    near(whole, 180.0 * 12.002, 180.0 * 12.002 * 0.004, "the whole road: 180 x 12 = 2160 by hand");
    near(z_at(&mut p, 150.0, 120.0), 101.0, 1e-6, "the road stands at 101 at x = 150");
    p.change("clip", &mut |s: &mut Value| {
        s["merge"] = json!({ "order": {}, "clips": [{ "id": "cl1", "name": "Skew end", "shape": { "kind": "parcel", "id": "r1" }, "mode": "in", "targets": ["a1"] }] });
    });
    let c = item(&mut p, "a1");
    assert_eq!(num(&c["clip"], "parts"), 1.0, "the corridor is clipped to the skew shape");
    near(z_at(&mut p, 99.0, 120.0), 101.0, 1e-6, "101 before the skew line");
    near(z_at(&mut p, 101.0, 120.0), 100.0, 1e-6, "ground after the skew line");
    near(z_at(&mut p, 101.5, 124.0), 101.0, 1e-6, "the skew line at y = 124 is x = 102");
    near(z_at(&mut p, 150.0, 120.0), 100.0, 1e-6, "ground beyond the clip");
    let v = p.volumes(0.25).expect("volumes");
    near(num(&v, "fill"), 90.0 * 12.002, 90.0 * 12.002 * 0.006, "the clipped road: 90 x 12 = 1080 by hand");
    let lines = c["shown"]["lines"].as_object().cloned().unwrap_or_default();
    assert!(!lines.is_empty(), "its lines are shown");
    for (_k, runs) in lines {
        for run in runs.as_array().cloned().unwrap_or_default() {
            for q in run.as_array().cloned().unwrap_or_default() {
                assert!(num(&q, "x") <= 112.0, "its lines are drawn only inside the shape");
            }
        }
    }
}

#[test]
fn the_project_file_and_clip_areas() {
    let mut p = site();
    p.change("all", &mut |s: &mut Value| {
        if let Some(a) = s["pads"].as_array_mut() {
            a.push(pad("p1", "A", 40.0, 40.0, 80.0, 80.0, 102.0));
        }
        if let Some(a) = s["parcels"].as_array_mut() {
            a.push(json!({ "id": "r1", "name": "S", "pts": sq_pts(60.0, 60.0, 100.0, 100.0) }));
        }
        s["merge"] = json!({ "order": { "p1": 2 }, "clips": [{ "id": "cl7", "name": "S", "shape": { "kind": "parcel", "id": "r1" }, "mode": "out", "targets": null }] });
    });
    let file = p.to_json();
    assert!(file.get("merge").is_some(), "the file carries merge {{ order, clips }}");
    assert_eq!(file["merge"]["order"]["p1"], json!(2));
    assert_eq!(file["merge"]["clips"][0]["id"], json!("cl7"));
    let (mut r, notes) = Project::from_json(&file).expect("opens");
    assert!(notes.is_empty(), "no notes: {notes:?}");
    assert_eq!(
        js_stringify(r.state.get("merge").unwrap_or(&Value::Null)),
        js_stringify(p.state.get("merge").unwrap_or(&Value::Null)),
        "opened again: the same order and clips"
    );
    near(num(&r.volumes(0.5).expect("volumes"), "fill"), num(&p.volumes(0.5).expect("volumes"), "fill"), 1e-9, "and the same volume");
    let nid = r.next_id("cl");
    let n: f64 = nid.trim_start_matches("cl").parse().unwrap_or(0.0);
    assert!(n > 7.0, "a new clip id does not reuse cl7 ({nid})");
    let q = {
        let mut q = Project::new();
        q.set_points(
            vec![
                Pt { n: "1".into(), x: 0.0, y: 0.0, z: Some(1.0), d: String::new(), blk: None },
                Pt { n: "2".into(), x: 9.0, y: 0.0, z: Some(1.0), d: String::new(), blk: None },
                Pt { n: "3".into(), x: 0.0, y: 9.0, z: Some(1.0), d: String::new(), blk: None },
            ],
            "g",
        );
        q
    };
    assert!(q.to_json().get("merge").is_none(), "a project with no order or clip writes no merge key");
    // junk in the file is cleaned
    let mut j = p.to_json();
    j["merge"] = json!({ "order": { "bad id!": 3, "p1": 2.00049 }, "clips": [{ "id": "cl2", "name": "a\u{0000}b", "shape": { "kind": "pad", "id": "p1" }, "mode": "weird" }] });
    let c = Project::from_json(&j).expect("opens").0;
    assert_eq!(c.state["merge"]["order"]["p1"].as_f64(), Some(2.0), "the order is rounded");
    assert!(c.state["merge"]["order"].get("bad id!").is_none(), "a bad id is left out");
    assert_eq!(c.state["merge"]["clips"][0]["name"], json!("a b"), "the clip name is cleaned");
    assert_eq!(c.state["merge"]["clips"][0]["mode"], json!("out"), "an unknown mode is out");

    // clip areas with their own gridding method (0.13 D9.6)
    let mut areas = Vec::new();
    for x in (0..=100).step_by(10) {
        for y in (0..=100).step_by(10) {
            areas.push(json!([x.to_string(), x, y, 2.0 * x as f64 + 3.0 * y as f64 + 5.0, "G"]));
        }
    }
    let base = json!({
        "format": "civilcraft-project", "version": 1, "name": "area", "units": "ft", "seq": 500, "points": areas,
        "parcels": [{ "id": "r1", "name": "Pond", "pts": sq_pts(30.0, 30.0, 70.0, 70.0) }],
        "surface": { "descKeys": [], "lineCodes": { "on": false, "begin": [], "end": [], "close": [] }, "method": "idw", "gridStep": 5 },
        "display": { "interval": 2 }
    });
    let mut old = Project::from_json(&base).expect("opens").0;
    assert!(old.eg().surface.is_some(), "an old file builds");
    let with_clip = {
        let mut b = base.clone();
        b["merge"] = json!({ "order": {}, "clips": [{ "id": "cl1", "name": "Pond", "shape": { "kind": "parcel", "id": "r1" }, "mode": "ground", "targets": null, "grid": { "method": "polyreg", "power": 1 } }] });
        b
    };
    let mut proj = Project::from_json(&with_clip).expect("opens").0;
    let e = proj.eg();
    assert!(e.surface.is_some(), "the project surface builds");
    assert!(
        e.report.notes.iter().any(|n| n.contains("Area Pond:") && n.contains("Polynomial regression")),
        "the report says which area used which method: {:?}",
        e.report.notes
    );
    near(
        e.surface.as_ref().and_then(|s| s.z_at(50.0, 50.0)).unwrap_or(f64::NAN),
        2.0 * 50.0 + 3.0 * 50.0 + 5.0,
        1e-6,
        "the project surface at the middle of the area is the plane",
    );
    let back = proj.to_json();
    assert_eq!(back["merge"]["clips"][0]["grid"]["method"], json!("polyreg"), "the file keeps the area's method");
    assert_eq!(back["merge"]["clips"][0]["mode"], json!("ground"), "and its mode");
    let mut re = Project::from_json(&back).expect("opens").0;
    assert!(re.eg().report.notes.iter().any(|n| n.starts_with("Area Pond")), "reopened: the same area");
    // mode ground cuts no design object
    let g =
        cc_civil::surface_merge::clips_for(proj.state.get("merge").unwrap_or(&Value::Null), "p1", &|sh: &Value| proj.merge_shape(sh), &[]);
    assert!(g.is_none(), "a clip of mode ground cuts no design object");
}
