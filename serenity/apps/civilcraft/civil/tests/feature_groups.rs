//! cc-civil's `feature-groups.js` against the frozen 0.14.0 test `tests/bin/test-civilcraft-groups-1203.mjs`:
//! one group by hand (a closed line at 102: area 1,600, 16 edge points, 14 triangles, fill 3,200), a group with a
//! survey point (a pyramid: 17 points, 16 triangles), and the project file's untrusted / round-trip rules. The merge
//! order / clip sections await the merge modules (not ported).

use cc_civil::feature_groups as fg;
use cc_civil::points::Pt;
use cc_civil::project::Project;
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn site() -> Project {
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
    p
}
fn sq(id: &str, name: &str, x0: f64, y0: f64, x1: f64, y1: f64, z: f64) -> Value {
    json!({ "id": id, "name": name, "closed": true, "use": "off", "daylight": false, "cut": 2, "fill": 3,
        "pts": [{ "x": x0, "y": y0, "z": z }, { "x": x1, "y": y0, "z": z }, { "x": x1, "y": y1, "z": z }, { "x": x0, "y": y1, "z": z }] })
}
fn grp(id: &str, name: &str, lines: &[&str]) -> Value {
    json!({ "id": id, "name": name, "on": true, "members": lines.iter().map(|l| json!({ "kind": "line", "id": l })).collect::<Vec<_>>(),
        "boundary": null })
}

#[test]
fn one_group_by_hand() {
    let mut p = site();
    p.change("f", &mut |s: &mut Value| {
        s["features"] = json!([sq("f1", "Pad edge", 40.0, 40.0, 80.0, 80.0, 102.0)]);
    });
    p.change("g", &mut |s: &mut Value| {
        let mut g = grp("fg1", "Parking", &["f1"]);
        g["boundary"] = json!("f1");
        s["featureGroups"] = json!([g]);
    });
    let g = p.state["featureGroups"][0].clone();
    let b = p.group_built(&g);
    let _s = b.surface.as_ref().expect("a surface from one closed line");
    assert!(b.problems.is_empty(), "{:?}", b.problems);
    near(b.stats.as_ref().and_then(|s| s["area2d"].as_f64()).unwrap_or(0.0), 1600.0, 1e-6, "area 1,600");
    assert_eq!(b.stats.as_ref().and_then(|s| s["points"].as_u64()), Some(16), "16 edge points (stroked every 10 ft)");
    assert_eq!(b.stats.as_ref().and_then(|s| s["triangles"].as_u64()), Some(14), "14 triangles");
    assert_eq!(b.stats.as_ref().and_then(|s| s["minZ"].as_f64()), Some(102.0));
    assert_eq!(b.stats.as_ref().and_then(|s| s["maxZ"].as_f64()), Some(102.0));
    let g1 = p.graded();
    let gs = g1.surface.as_ref().expect("proposed surface");
    near(gs.elevation_at(60.0, 60.0, 1e-9).unwrap_or(f64::NAN), 102.0, 1e-6, "102 inside");
    near(gs.elevation_at(100.0, 60.0, 1e-9).unwrap_or(f64::NAN), 100.0, 1e-6, "100 outside");
    near(gs.elevation_at(30.0, 60.0, 1e-9).unwrap_or(f64::NAN), 100.0, 1e-6, "100 outside on the other side");
    let it = g1.items.iter().find(|x| x.id == json!("fg1")).cloned();
    assert!(it.as_ref().is_some_and(|x| x.kind == "group"), "one grading item of kind group");
    let v = p.volumes(0.5).expect("volumes");
    near(v["fill"].as_f64().unwrap_or(0.0), 3200.0, 25.0, "fill 1,600 × 2 = 3,200 cu ft");
    near(v["cut"].as_f64().unwrap_or(0.0), 0.0, 1e-6, "no cut");
    let m = fg::members_of(&g);
    assert_eq!(
        (m["lines"].as_array().map(Vec::len), m["points"].as_array().map(Vec::len)),
        (Some(1), Some(0)),
        "members: one line, no points"
    );
    assert_eq!(p.group_outline("fg1").map(|o| o.len()), Some(4), "its outline is a merge shape (4 corners)");
    p.change("off", &mut |s: &mut Value| {
        s["featureGroups"][0]["on"] = json!(false);
    });
    assert_eq!(p.graded().items.len(), 0, "switched off: no grading item");
    p.undo();
    assert_eq!(p.graded().surface.as_ref().and_then(|s| s.elevation_at(60.0, 60.0, 1e-9)), Some(102.0), "undo: it is back");
}

#[test]
fn points_join_a_group() {
    let mut p = site();
    p.change("f", &mut |s: &mut Value| {
        s["features"] = json!([sq("f9", "Top", 140.0, 100.0, 180.0, 140.0, 110.0)]);
    });
    let pt_n = p.points.iter().find(|q| (q.x - 160.0).abs() < 1e-9 && (q.y - 120.0).abs() < 1e-9).map(|q| q.n.clone()).unwrap_or_default();
    p.change("g", &mut |s: &mut Value| {
        s["featureGroups"] = json!([{ "id": "fg1", "name": "Mound", "on": true, "boundary": "f9",
            "members": [{ "kind": "line", "id": "f9" }, { "kind": "point", "id": pt_n }] }]);
    });
    let g = p.state["featureGroups"][0].clone();
    let b = p.group_built(&g);
    let s = b.surface.as_ref().expect("group with a point");
    let st = b.stats.clone().unwrap_or(Value::Null);
    assert_eq!(st["points"], json!(17), "16 edge points + the middle point");
    assert_eq!(st["triangles"], json!(16), "16 triangles");
    near(st["area2d"].as_f64().unwrap_or(0.0), 1600.0, 1e-6, "area 1,600");
    near(s.elevation_at(160.0, 120.0, 1e-9).unwrap_or(f64::NAN), 100.0, 1e-9, "100 at the point");
    near(s.elevation_at(150.0, 120.0, 1e-9).unwrap_or(f64::NAN), 105.0, 1e-9, "105 half way out (150, 120)");
    near(s.elevation_at(140.0, 120.0, 1e-9).unwrap_or(f64::NAN), 110.0, 1e-9, "110 on the edge");
    assert_eq!(b.counts_points, 1, "one point counted");
}

#[test]
fn the_project_file_rules() {
    let c = fg::clean_group(Some(
        &json!({ "id": "fg3", "name": format!("  A\u{0}B  {}", "x".repeat(300)), "on": false, "boundary": "f2; drop",
        "members": [{ "kind": "line", "id": "f1" }, { "kind": "line", "id": "f1" }, { "kind": "line", "id": "../x" },
            { "kind": "template", "id": "t1" }, { "kind": "point", "id": 12 }, null, "x"] }),
    ))
    .expect("cleaned");
    assert_eq!(c["id"], json!("fg3"), "id kept");
    assert_eq!(c["on"], json!(false), "on false");
    assert!(c["boundary"].is_null(), "a bad boundary dropped");
    let nm = c["name"].as_str().unwrap_or("");
    assert_eq!(nm.chars().count(), 120, "the name is cut to 120");
    assert!(!nm.contains('\u{0}'), "and cleaned");
    assert_eq!(
        c["members"],
        json!([{ "kind": "line", "id": "f1" }, { "kind": "point", "id": "12" }]),
        "duplicates, bad ids and unknown kinds dropped"
    );
    assert!(fg::clean_group(Some(&json!("x"))).is_none() && fg::clean_group(None).is_none(), "not an object: nothing");
    assert!(fg::KINDS.contains(&"template"), "the feature template kind is one of the member kinds");
    let mut p = site();
    assert!(p.to_json().get("featureGroups").is_none(), "no groups: the file has no featureGroups key");
    p.change("f", &mut |s: &mut Value| {
        s["features"] = json!([sq("f1", "A", 40.0, 40.0, 80.0, 80.0, 102.0)]);
    });
    p.change("g", &mut |s: &mut Value| {
        let mut g = grp("fg1", "One", &["f1"]);
        g["boundary"] = json!("f1");
        s["featureGroups"] = json!([g]);
    });
    let j = p.to_json();
    let (mut q, _) = Project::from_json(&j).expect("reopen");
    assert_eq!(q.state["featureGroups"], p.state["featureGroups"], "save and reopen: the group is the same");
    near(
        q.graded().surface.as_ref().and_then(|s| s.elevation_at(60.0, 60.0, 1e-9)).unwrap_or(f64::NAN),
        102.0,
        1e-6,
        "and grades the same",
    );
    let mut j2 = j.clone();
    if let Some(a) = j2.get_mut("featureGroups").and_then(Value::as_array_mut) {
        a.push(json!({ "id": "fg1", "name": "Dup", "members": [] }));
        a.push(json!({ "id": "zzz", "name": "NoId", "members": [{ "kind": "line", "id": "f1" }] }));
    }
    let (r, _) = Project::from_json(&j2).expect("open");
    let list = r.state["featureGroups"].as_array().cloned().unwrap_or_default();
    assert_eq!(list.len(), 2, "a repeated id is dropped; a missing id gets a new one");
    let ids: std::collections::HashSet<String> = list.iter().filter_map(|x| x["id"].as_str().map(str::to_string)).collect();
    assert_eq!(ids.len(), 2, "ids are unique");
    assert!(
        list.iter().any(|x| x["id"].as_str().is_some_and(|id| id.starts_with("fg")) && x["name"] == json!("NoId")),
        "the missing id got a new fg id"
    );
}
