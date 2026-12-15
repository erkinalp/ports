//! corridor-objects.js: the corridor object view over the alignment's `corridor` / `corridors`, the corridor edits, the
//! Merge / clip bookkeeping, and alignments referenced from another project file (copy, read-only restore, reload).

use cc_civil::corridor_objects::*;
use serde_json::{Value, json};
use std::cell::Cell;

fn ids(prefix: &str, next: &Cell<u64>) -> String {
    let n = next.get();
    next.set(n + 1);
    format!("{prefix}{n}")
}
fn state() -> Value {
    json!({
        "seq": 30,
        "alignments": [{
            "id": "a1", "name": "Main St", "start": 0,
            "pis": [{ "x": 0, "y": 0, "r": 0 }, { "x": 1000, "y": 0, "r": 0 }],
            "pvis": [{ "sta": 0, "z": 100, "L": 0 }, { "sta": 1000, "z": 100, "L": 0 }],
            "corridor": { "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
                "from": 0, "to": 500, "regions": [{ "from": 0, "L": { "uses": [{ "tpl": "tp1" }], "end": { "tpl": "tp3" } }, "R": { "uses": [], "end": { "tpl": "tp3" } } }] }
        }]
    })
}

#[test]
fn one_corridor_per_alignment_and_splitting_it() {
    let mut s = state();
    let list = corridor_objects(&s);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["key"], json!("a1"));
    assert_eq!(list[0]["main"], json!(true));
    assert_eq!(list[0]["name"], json!("Main St"), "named after the alignment");
    assert_eq!(list[0]["on"], json!(true));
    let next = Cell::new(40);
    let id = add_corridor(&mut s, "a1", &|p| ids(p, &next), &json!({ "end": 1000, "name": "Second half" })).expect("a second corridor");
    let list = corridor_objects(&s);
    assert_eq!(list.len(), 2);
    assert_eq!(list[1]["key"], json!(id));
    assert_eq!(list[1]["from"].as_f64(), Some(500.0), "starts where the main one ends");
    assert_eq!(list[1]["to"].as_f64(), Some(1000.0));
    assert_eq!(list[1]["name"], json!("Second half"));
    // renaming: main and other, and the main's empty name goes back to the alignment's
    assert!(rename_corridor(&mut s, "a1", "West half"));
    assert!(rename_corridor(&mut s, &id, "East half"));
    assert_eq!(corridor_objects(&s)[0]["name"], json!("West half"));
    assert_eq!(corridor_objects(&s)[1]["name"], json!("East half"));
    assert!(rename_corridor(&mut s, "a1", ""));
    assert_eq!(corridor_objects(&s)[0]["name"], json!("Main St"));
    assert!(s["alignments"][0]["corridor"].get("name").is_none(), "no name key when it goes back");
    // ranges
    assert!(set_corridor_range(&mut s, &id, Some(600.0), Some(1000.0)));
    assert_eq!(corridor_objects(&s)[1]["from"].as_f64(), Some(600.0));
    assert!(!set_corridor_range(&mut s, &id, Some(900.0), Some(800.0)), "a backwards range is refused");
    assert_eq!(corridor_objects(&s)[1]["from"].as_f64(), Some(600.0));
    assert!(set_corridor_range(&mut s, &id, Some(500.0), Some(1000.0)));
    assert!(set_corridor_on(&mut s, &id, false));
    assert_eq!(corridor_objects(&s)[1]["on"], json!(false));
    // save and reopen keep both
    let back: Value = serde_json::from_str(&s.to_string()).expect("round trip");
    assert_eq!(back["alignments"][0]["corridors"], s["alignments"][0]["corridors"]);
    assert_eq!(back["alignments"][0]["corridor"]["to"].as_f64(), Some(500.0));
}

#[test]
fn merge_order_removing_and_re_linking() {
    let mut s = state();
    let next = Cell::new(40);
    let k2 = add_corridor(&mut s, "a1", &|p| ids(p, &next), &json!({ "end": 1000, "name": "Second half" })).expect("second");
    s["alignments"].as_array_mut().unwrap().push(
        json!({ "id": "a2", "name": "Side St", "start": 60, "pis": [], "pvis": [], "corridor": { "on": false, "from": 0, "to": 100 } }),
    );
    s["merge"] = json!({ "order": { "a1": 1, k2.clone(): -1 }, "clips": [{ "id": "c1", "targets": [k2.clone()], "kind": "x" }] });
    let moved = move_corridor(&mut s, &k2, "a2", &|p| ids(p, &next));
    assert_eq!(moved, Some(k2.clone()), "a corridor linked to another alignment keeps its id");
    assert_eq!(s["alignments"][1]["corridors"][0]["id"], json!(k2));
    assert!(s["alignments"][0].get("corridors").is_none(), "the old list goes");
    let nid = move_corridor(&mut s, "a1", "a2", &|p| ids(p, &next)).expect("the main moved");
    assert_ne!(nid, "a1");
    assert!(s["alignments"][0]["corridor"].is_null());
    assert_eq!(s["alignments"][1]["corridors"].as_array().unwrap().len(), 2);
    assert_eq!(s["merge"]["order"][&nid], json!(1), "its place in the merge order moved");
    assert!(s["merge"]["order"].get("a1").is_none());
    assert!(remove_corridor(&mut s, &k2));
    assert!(s["merge"]["order"].get(&k2).is_none(), "removing it takes its order away");
    assert!(s["merge"]["clips"][0]["targets"].is_null(), "and its clip target");
    assert_eq!(corridor_objects(&s).len(), 2, "the others stay");
    assert_eq!(s["alignments"][1]["corridors"].as_array().unwrap().len(), 1);
}

#[test]
fn an_alignment_from_another_file_is_copied_read_only_and_reloaded() {
    let other = json!({
        "alignments": [{ "id": "a7", "name": "Highway 10 mile", "start": 0, "pis": [{ "x": 0, "y": 0, "r": 0 }, { "x": 1000, "y": 0, "r": 0 }],
            "pvis": [{ "sta": 0, "z": 100, "L": 0 }, { "sta": 1000, "z": 100, "L": 0 }],
            "corridor": { "on": true, "from": 0, "to": 1000, "regions": [{ "from": 0, "L": { "uses": [{ "tpl": "tp1" }] }, "R": { "uses": [] } }] } }],
        "templates": [{ "id": "tp1", "name": "Lanes", "points": [] }],
        "merge": { "clips": [{ "id": "c9", "targets": ["a7"] }] }
    });
    assert_eq!(alignments_of(&other).len(), 1);
    let mut mine = json!({ "alignments": [], "seq": 30 });
    let next = Cell::new(60);
    let id = reference_alignment(
        &mut mine,
        &other,
        "a7",
        "highway.civilcraft",
        &|p| ids(p, &next),
        "2026-12-03T10:00:00Z",
        &json!({ "corridor": true }),
    )
    .expect("copied");
    let a = &mine["alignments"][0];
    assert_eq!(a["id"], json!(id));
    assert_eq!(a["name"], json!("Highway 10 mile"));
    assert_eq!(a["ref"]["file"], json!("highway.civilcraft"));
    assert_eq!(a["ref"]["id"], json!("a7"));
    assert_eq!(a["ref"]["corridor"], json!(true));
    assert_eq!(a["pis"], other["alignments"][0]["pis"], "same plan");
    assert_eq!(a["pvis"].as_array().unwrap().len(), 2);
    assert_eq!(a["corridor"]["regions"][0]["L"]["uses"][0]["tpl"], json!("tp1"));
    assert_eq!(mine["templates"].as_array().unwrap().len(), 1, "its corridor's template was brought along");
    // a corridor on the copy is this file's own; the geometry is read-only
    let snap = ref_snapshot(&mine);
    mine["alignments"][0]["pis"][1]["x"] = json!(2000);
    mine["alignments"][0]["name"] = json!("Mine");
    let back = ref_restore(&mut mine, &snap);
    assert_eq!(back, vec!["Mine".to_string()], "the name is this file's, so the put-back keeps it");
    assert_eq!(mine["alignments"][0]["pis"][1]["x"], json!(1000), "the geometry is put back");
    assert_eq!(mine["alignments"][0]["name"], json!("Mine"), "the name stays this file's");
    // reload after the source changed
    let other2 = {
        let mut o = other.clone();
        o["alignments"][0]["pvis"] = json!([{ "sta": 0, "z": 105, "L": 0 }, { "sta": 1000, "z": 105, "L": 0 }]);
        o
    };
    let r = reload_reference(&mut mine, &id, &other2, "2026-12-04T00:00:00Z", None);
    assert_eq!(r["ok"], json!(true));
    assert_eq!(r["changed"], json!(true));
    assert_eq!(mine["alignments"][0]["pvis"][0]["z"].as_f64(), Some(105.0), "the new profile is picked up");
    assert_eq!(mine["alignments"][0]["ref"]["at"], json!("2026-12-04T00:00:00Z"));
    let r2 = reload_reference(&mut mine, &id, &other2, "2026-12-05T00:00:00Z", None);
    assert_eq!(r2["ok"], json!(true));
    assert_eq!(r2["changed"], json!(false), "reloading the same file changes nothing");
    let miss = reload_reference(&mut mine, &id, &json!({ "alignments": [] }), "2026-12-06T00:00:00Z", None);
    assert_eq!(miss["ok"], json!(false));
    assert_eq!(miss["why"], json!("missing"));
    // the reference as read from a project file
    let c = clean_ref(Some(&json!({ "file": "x".repeat(500), "id": 5, "name": "N\u{1}ame", "at": {}, "corridor": true, "ground": true })));
    let c = c.expect("valid by name");
    assert_eq!(c["name"], json!("N ame"), "control characters become spaces");
    assert_eq!(c["file"].as_str().unwrap().len(), 200);
    assert_eq!(c["corridor"], json!(true));
    assert!(clean_ref(Some(&json!({ "id": 5, "name": {} }))).is_none(), "nothing usable = null");
    assert_eq!(source_of(&mine["alignments"][0], &other).unwrap()["id"], json!("a7"));
    assert!(source_of(&mine["alignments"][0], &json!({ "alignments": [] })).is_none());
}

#[test]
fn what_the_source_corridors_use_that_stays_behind() {
    let other = json!({
        "alignments": [{ "id": "a7", "corridor": { "targets": ["a1"], "regions": [{ "L": { "uses": [{ "tpl": "tp1", "targets": { "a": 1, "b": 2 } }], "end": { "tpl": "tp3" } }, "R": { "uses": [] } }] } }],
        "merge": { "clips": [{ "id": "c9", "targets": ["a7"] }, { "id": "c10", "targets": ["a8"] }] }
    });
    let notes = bundle_notes(&other, "a7");
    assert_eq!(notes["targets"], json!(3), "the corridor's targets + the use's targets");
    assert_eq!(notes["clips"], json!(1));
}

#[test]
fn the_source_ground_comes_as_tins() {
    let mut empty = cc_civil::project::Project::new();
    assert!(ground_of_project(&mut empty).is_empty(), "a project with no ground brings none");
    let mut p = cc_civil::project::Project::new();
    let pt = |n: &str, x: f64, y: f64, z: f64| cc_civil::points::Pt { n: n.into(), x, y, z: Some(z), d: "G".into(), blk: None };
    p.set_points(
        vec![pt("1", 0.0, 0.0, 90.0), pt("2", 100.0, 0.0, 90.0), pt("3", 100.0, 100.0, 90.0), pt("4", 0.0, 100.0, 90.0)],
        "ground",
    );
    let g = ground_of_project(&mut p);
    assert_eq!(g.len(), 1, "the existing ground");
    assert_eq!(g[0]["role"], json!("ground"));
    assert!(g[0]["pts"].as_array().unwrap().len() >= 3, "the TIN's points");
    assert!(!g[0]["faces"].as_array().unwrap().is_empty(), "and its faces");
}

#[test]
fn the_corridor_entries_and_their_order() {
    let s = json!({
        "alignments": [
            { "id": "a1", "name": "Main", "corridor": { "on": true }, "corridors": [
                { "id": "cr1", "on": true, "regions": [{ "from": 0, "L": { "uses": [{ "tpl": "tp1", "targets": { "X": { "kind": "corridor", "id": "a2" } } }] } }] }
            ] },
            { "id": "a2", "name": "Side", "corridor": { "on": true, "targets": [{ "kind": "corridor", "id": "a1" }] } },
            { "id": "a3", "name": "Loop A", "corridor": { "on": true, "targets": [{ "kind": "corridor", "id": "a4" }] } },
            { "id": "a4", "name": "Loop B", "corridor": { "on": true, "targets": [{ "kind": "corridor", "id": "a3" }] } }
        ]
    });
    let entries = corridor_entries(&s);
    assert_eq!(entries.len(), 5, "a1, cr1, a2, a3, a4: {}", entries.len());
    assert_eq!(entries[1]["key"], json!("cr1"));
    assert_eq!(entries[1]["main"], json!(false));
    let junctions = vec![json!({ "major": "a1", "minor": "a2", "end": "end" })];
    let o = corridor_order(&s, &junctions);
    let order: Vec<&str> = o["order"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let pos = |k: &str| order.iter().position(|x| *x == k).unwrap_or(999);
    assert!(pos("a1") < pos("a2"), "the major road before the minor side road: {order:?}");
    assert!(pos("a2") < pos("cr1"), "cr1 targets a2, so after it: {order:?}");
    assert!(order.contains(&"a3") && order.contains(&"a4"), "both loop roads are in the order: {order:?}");
    // the loop a3 <-> a4: one of them sees its target on the stack
    assert!(!o["loops"].as_array().unwrap().is_empty(), "a target that closes a loop is marked: {}", o["loops"]);
    let entry = entries.iter().find(|e| e["key"] == json!("cr1")).unwrap();
    assert_eq!(entry["alignment"], json!("a1"));
}

#[test]
fn the_corridor_panel_model() {
    let s = json!({
        "alignments": [
            { "id": "a1", "name": "Main", "corridor": { "on": true, "to": 500 }, "corridors": [{ "id": "cr30", "on": true, "name": "East half", "from": 500, "to": 1000 }] },
            { "id": "a2", "name": "Side", "corridor": { "on": true, "targets": [{ "kind": "corridor", "id": "a1" }] } }
        ]
    });
    let p = corridor_panel(&s, &[json!({ "major": "a1", "minor": "a2" })]);
    let rows = p["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 3, "the three on-corridors");
    let row = |k: &str| rows.iter().find(|r| r["key"] == json!(k)).cloned().expect("a row");
    assert!(row("a1")["order"].as_u64().is_some(), "every row carries its order index");
    assert!(row("a1")["order"].as_u64().unwrap() < row("a2")["order"].as_u64().unwrap(), "the junction's major before the minor: {p}");
    assert!(
        row("a1")["order"].as_u64().unwrap() < row("cr30")["order"].as_u64().unwrap(),
        "the main corridor and its sub-corridor keep the alignment order: {}",
        p["order"]
    );
    assert_eq!(row("cr30")["name"], json!("East half"), "the panel names from the corridor object");
    assert_eq!(row("a1")["name"], json!("Main"), "the main corridor's name falls back to the alignment's");
    assert!(row("cr30")["loops"].is_array());
    let opts = corridor_target_options(&s, "a1");
    assert_eq!(opts.len(), 2, "the other corridors are target options");
    assert!(opts.iter().all(|o| o["key"] != json!("a1")));
}
