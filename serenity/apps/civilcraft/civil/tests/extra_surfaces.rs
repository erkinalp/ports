//! cc-civil's `extra-surfaces.js` against the values in the frozen 0.14.0 test
//! `tests/bin/test-civilcraft-extra-surfaces.mjs` (the project API, switching the existing ground, limits and untrusted
//! files; the LandXML / IFC import and export of the JS test wait for those formats).

use cc_civil::extra_surfaces as xs;
use cc_civil::points::Pt;
use cc_civil::project::Project;
use serde_json::{Value, json};

fn grid(x0: f64, y0: f64, n: usize, z0: f64, slope: f64, step: f64) -> Value {
    let mut pts = Vec::new();
    let mut faces = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            pts.push(json!({ "x": x0 + i as f64 * step, "y": y0 + j as f64 * step, "z": z0 + slope * i as f64 * step }));
        }
    }
    let at = |i: usize, j: usize| j * (n + 1) + i;
    for j in 0..n {
        for i in 0..n {
            faces.push(json!([at(i, j), at(i + 1, j), at(i + 1, j + 1)]));
            faces.push(json!([at(i, j), at(i + 1, j + 1), at(i, j + 1)]));
        }
    }
    json!({ "pts": pts, "faces": faces })
}

#[test]
fn the_project_api_and_the_project_file() {
    let a = grid(1000.0, 2000.0, 4, 100.0, 0.01, 10.0);
    let b = grid(1000.0, 2000.0, 4, 95.0, 0.01, 10.0);
    let c = grid(1000.0, 2000.0, 3, 90.0, 0.01, 10.0);
    let mut p = Project::new();
    p.state["units"] = json!("m");
    assert!(p.to_json().get("surfaces").is_none(), "no extra surfaces: no surfaces key");
    p.set_tin(
        "ground",
        a.clone(),
        Some(&mut |st: &mut Value| {
            st["surface"]["name"] = json!("Existing");
        }),
    );
    let n0 = p.undo_stack.len();
    let ids = p.add_extra_surfaces(
        "add",
        &[
            json!({ "name": "Stripped", "pts": b["pts"], "faces": b["faces"], "from": "ifc" }),
            json!({ "name": "Stockpile", "pts": c["pts"], "faces": c["faces"] }),
        ],
    );
    assert_eq!(ids.len(), 2);
    assert_eq!(p.extra_list().len(), 2);
    assert_eq!(p.undo_stack.len(), n0 + 1, "two extra surfaces in ONE undo step");
    assert_eq!(p.extra_built(&ids[0]).surface.as_ref().map(|s| s.stats().triangles), Some(32));
    assert_eq!(p.extra_built(&ids[1]).surface.as_ref().map(|s| s.stats().triangles), Some(18));
    p.undo();
    assert!(p.extra_list().is_empty() && p.xtins.is_empty() && p.to_json().get("surfaces").is_none(), "undo takes both out");
    p.redo();
    assert_eq!(p.extra_list().len(), 2);
    assert_eq!(p.xtins.len(), 2);
    let json = p.to_json();
    assert_eq!(json["surfaces"].as_array().map(Vec::len), Some(2));
    assert_eq!(json["surfaces"][0]["tin"]["pts"].as_array().map(Vec::len), Some(25));
    assert_eq!(json["surfaces"][0]["from"], json!("ifc"));
    let (mut q, _) = Project::from_json(&json).expect("reopen");
    let names: Vec<String> = q.extra_list().iter().map(|m| m["name"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(names, vec!["Stripped", "Stockpile"]);
    assert_eq!(q.xtins.len(), 2);
    let second = q.extra_list()[1]["id"].as_str().unwrap_or("").to_string();
    assert_eq!(q.extra_built(&second).surface.as_ref().map(|s| s.stats().triangles), Some(18));
    assert_eq!(q.extra_list()[0]["id"], json["surfaces"][0]["id"]);
    let nid = q.next_id("sf");
    assert!(nid.starts_with("sf") && nid.len() > 2, "a new id goes past the saved ones: {nid}");
    // 3D views and export
    assert_eq!(q.extra_views3d().len(), 2);
    let first = q.extra_list()[0]["id"].as_str().unwrap_or("").to_string();
    assert!(q.show_extra_surface(&first, false));
    assert_eq!(q.extra_views3d().len(), 1);
    assert!(q.show_extra_surface(&first, true));
    let ex = q.extra_for_export();
    assert_eq!(ex.len(), 2);
    assert_eq!(ex[0]["pts"].as_array().map(Vec::len), Some(25));
    // rename / remove / undo
    assert!(q.rename_extra_surface(&first, "Stripped surface"));
    assert_eq!(q.extra_list()[0]["name"], json!("Stripped surface"));
    q.undo();
    assert_eq!(q.extra_list()[0]["name"], json!("Stripped"));
    let rid = q.extra_list()[1]["id"].as_str().unwrap_or("").to_string();
    assert!(q.remove_extra_surface(&rid));
    assert_eq!(q.extra_list().len(), 1);
    assert!(!q.xtins.contains_key(&rid));
    q.undo();
    assert_eq!(q.extra_list().len(), 2);
    assert!(q.xtins.contains_key(&rid));
}

#[test]
fn switching_the_existing_ground() {
    let a = grid(1000.0, 2000.0, 4, 100.0, 0.01, 10.0);
    let b = grid(1000.0, 2000.0, 4, 95.0, 0.01, 10.0);
    let mut p = Project::new();
    p.state["units"] = json!("m");
    p.set_tin(
        "ground",
        a.clone(),
        Some(&mut |st: &mut Value| {
            st["surface"]["name"] = json!("Existing");
        }),
    );
    let ids = p.add_extra_surfaces("add", &[json!({ "name": "Stripped", "pts": b["pts"], "faces": b["faces"] })]);
    let bid = ids[0].clone();
    let z0 = p.eg().surface.as_ref().and_then(|s| s.elevation_at(1010.0, 2010.0, 1e-9)).unwrap_or(f64::NAN);
    let n0 = p.undo_stack.len();
    assert!(p.use_extra_as_ground(&bid));
    assert_eq!(p.undo_stack.len(), n0 + 1, "Use as existing ground is one undo step");
    assert_eq!(p.state["surface"]["name"], json!("Stripped"));
    let z1 = p.eg().surface.as_ref().and_then(|s| s.elevation_at(1010.0, 2010.0, 1e-9)).unwrap_or(f64::NAN);
    assert!((z1 - (z0 - 5.0)).abs() < 1e-9, "the chosen surface is the existing ground (5 m lower): {z0} → {z1}");
    assert_eq!(p.extra_list().len(), 1);
    assert_eq!(p.extra_list()[0]["name"], json!("Existing"));
    assert_ne!(p.extra_list()[0]["id"], json!(bid));
    p.undo();
    assert_eq!(p.state["surface"]["name"], json!("Existing"));
    let z2 = p.eg().surface.as_ref().and_then(|s| s.elevation_at(1010.0, 2010.0, 1e-9)).unwrap_or(f64::NAN);
    assert!((z2 - z0).abs() < 1e-9);
    assert_eq!(p.extra_list()[0]["name"], json!("Stripped"));
    assert!(p.xtins.contains_key(&bid));
    // a ground built from survey points becomes an extra TIN when it is replaced
    let mut q = Project::new();
    q.state["units"] = json!("m");
    let pts: Vec<Pt> = a["pts"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(i, p)| Pt {
            n: (i + 1).to_string(),
            x: p["x"].as_f64().unwrap_or(0.0),
            y: p["y"].as_f64().unwrap_or(0.0),
            z: p["z"].as_f64(),
            d: String::new(),
            blk: None,
        })
        .collect();
    q.set_points(pts, "pts");
    let ids = q.add_extra_surfaces("add", &[json!({ "name": "Other", "pts": b["pts"], "faces": b["faces"] })]);
    let cid = ids[0].clone();
    assert!(q.state["surface"].get("tin").is_none_or(Value::is_null));
    assert!(q.eg().surface.is_some(), "a ground built from points");
    assert!(q.use_extra_as_ground(&cid));
    assert!(q.state["surface"].get("tin").is_some_and(|t| !t.is_null()));
    assert_eq!(q.extra_list().len(), 1);
    let eid = q.extra_list()[0]["id"].as_str().unwrap_or("").to_string();
    assert_eq!(q.extra_built(&eid).surface.as_ref().map(|s| s.stats().points), Some(25));
}

#[test]
fn limits_untrusted_files_and_cleaning() {
    let c = grid(1000.0, 2000.0, 3, 90.0, 0.01, 10.0);
    let huge: Vec<Value> = (0..xs::MAX_EXTRA + 6)
        .map(|i| json!({ "id": format!("sf{}", i + 1), "name": format!("S{i}"), "tin": { "pts": c["pts"], "faces": c["faces"] } }))
        .collect();
    let bad = json!([
        { "name": "no faces", "tin": { "pts": c["pts"], "faces": [] } },
        { "name": "hole", "tin": { "pts": [null, c["pts"][0]], "faces": c["faces"] } },
        { "name": "index", "tin": { "pts": c["pts"], "faces": [[0, 1, 99999]] } },
        null, 5, { "name": "x" }
    ]);
    let mut list = bad.as_array().cloned().unwrap_or_default();
    list.extend(huge);
    let base = json!({ "format": "civilcraft-project", "version": 1, "name": "x", "units": "m", "points": [], "surfaces": list });
    let (p, notes) = Project::from_json(&base).expect("open");
    assert_eq!(p.extra_list().len(), xs::MAX_EXTRA, "at most 24 extra surfaces are kept");
    assert!(
        notes.contains(&cc_civil::i18n::t("xs.open.dropped", &[("n", 10.into())])),
        "what was left out is said (4 bad + 6 over the limit): {notes:?}"
    );
    let ids: std::collections::HashSet<String> = p.extra_list().iter().map(|m| m["id"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(ids.len(), p.extra_list().len(), "ids are unique");
    let base2 = json!({ "format": "civilcraft-project", "version": 1, "name": "x", "units": "m", "points": [],
        "surfaces": [{ "id": "sf1", "name": "a", "tin": c }, { "id": "sf1", "name": "b", "tin": c }, { "id": "<b>", "name": "\u{0}x\u{1}".repeat(100), "tin": c }] });
    let (p2, _) = Project::from_json(&base2).expect("open");
    let l = p2.extra_list();
    assert_eq!(l.len(), 3);
    let ids: std::collections::HashSet<String> = l.iter().map(|m| m["id"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(ids.len(), 3);
    assert!(l.iter().all(|m| m["id"].as_str().unwrap_or("").starts_with("sf")));
    assert!(l[2]["name"].as_str().unwrap_or("").chars().count() <= 120);
    assert!(!l[2]["name"].as_str().unwrap_or("").chars().any(|ch| ch.is_control()));
    let base3 = json!({ "format": "civilcraft-project", "version": 1, "name": "x", "units": "m", "points": [], "surfaces": "nope" });
    assert_eq!(Project::from_json(&base3).expect("open").0.extra_list().len(), 0);
    let base4 = json!({ "format": "civilcraft-project", "version": 1, "name": "x", "units": "m", "points": [] });
    assert_eq!(Project::from_json(&base4).expect("open").0.extra_list().len(), 0);
    // add past the limit keeps 24
    let items: Vec<Value> = (0..30).map(|i| json!({ "name": format!("x{i}"), "pts": c["pts"], "faces": c["faces"] })).collect();
    let mut p3 = Project::new();
    p3.add_extra_surfaces("x", &items);
    assert_eq!(p3.extra_list().len(), xs::MAX_EXTRA);
    // cleanExtraList and compactTin
    let (items, dropped) = xs::clean_extra_list(Some(&json!(list)), || "sfX".to_string());
    assert_eq!(items.len(), xs::MAX_EXTRA);
    assert_eq!(dropped, 4 + 6);
    let pt = xs::compact_tin(
        &json!({ "pts": [null, { "x": 1, "y": 2, "z": 3 }, { "x": 4, "y": 5, "z": 6 }], "faces": [[0, 1, 2], [1, 2, 1], [1, 2, 99]] }),
    );
    assert_eq!(pt["pts"].as_array().map(Vec::len), Some(2));
    assert_eq!(pt["faces"], json!([[0, 1, 0]]), "the face with the null point and the one past the list are left out");
    let tin = xs::clean_tin(
        Some(&json!({ "pts": [{ "x": 0, "y": 0, "z": 0 }, { "x": 1, "y": 0, "z": 0 }, { "x": 0, "y": 1, "z": 0 }], "faces": [[0, 1, 2]] })),
        100,
    );
    assert!(tin.is_some());
    assert!(xs::clean_tin(Some(&json!({ "pts": [null], "faces": [[0, 0, 0]] })), 100).is_none());
}
