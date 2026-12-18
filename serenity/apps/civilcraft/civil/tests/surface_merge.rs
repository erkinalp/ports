//! cc-civil's `surface-merge.js` pure part against the frozen 0.14.0 test `tests/bin/test-civilcraft-merge.mjs`
//! (0.12 #2167): the merge record and its cleaning, the order, the clips that apply to an item, `keyhole`, `splitRuns`,
//! `edgesNoWalls`, `owned`, `visibleRuns` and `clipBreaklines`. `clipPatch` (polygon booleans and sections.js) and the
//! grading / project integration await those modules.

use cc_civil::geo::{P2, P3, PZ};
use cc_civil::project::js_stringify;
use cc_civil::surface_merge as sm;
use cc_civil::tin::{self, Surface};
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P2> {
    vec![P2 { x: x0, y: y0 }, P2 { x: x1, y: y0 }, P2 { x: x1, y: y1 }, P2 { x: x0, y: y1 }]
}
fn rev(mut v: Vec<P2>) -> Vec<P2> {
    v.reverse();
    v
}
fn area(p: &[P2]) -> f64 {
    tin::poly_area(p).abs()
}
fn surf(pts: &[(f64, f64)], faces: &[[f64; 3]]) -> Surface {
    let ps: Vec<Option<P3>> = pts.iter().map(|(x, y)| Some(P3 { x: *x, y: *y, z: 0.0 })).collect();
    let fs: Vec<Vec<f64>> = faces.iter().map(|f| f.to_vec()).collect();
    tin::surface_from_faces(&ps, &fs).surface.expect("a surface")
}
fn pz(x: f64, y: f64, z: f64) -> PZ {
    PZ { x, y, z: Some(z) }
}

#[test]
fn clean_merge_keeps_only_what_is_well_formed() {
    let c = sm::clean_merge(Some(&json!({
        "order": { "p1": "x", "bad id!": 3, "p2": 1e9, "p3": 0, "p4": 2.00049 },
        "clips": [
            null, { "id": "zz" }, { "id": "cl1", "shape": { "kind": "hole", "id": "p1" } },
            { "id": "cl2", "name": "a\u{0000}b", "shape": { "kind": "pad", "id": "p1" }, "mode": "weird", "targets": ["p2", "p2", 7] },
            { "id": "cl2", "shape": { "kind": "pad", "id": "p1" } }
        ]
    })))
    .expect("a merge");
    assert_eq!(
        js_stringify(&c),
        r#"{"order":{"p4":2},"clips":[{"id":"cl2","name":"a b","shape":{"kind":"pad","id":"p1"},"mode":"out","targets":["p2"]}]}"#,
        "cleanMerge keeps only what is well formed"
    );
    assert!(sm::clean_merge(None).is_none(), "null → no merge");
    assert!(sm::clean_merge(Some(&json!({ "order": {}, "clips": [] }))).is_none(), "nothing useful → no merge key");
    assert!(sm::clean_merge(Some(&json!("x"))).is_none(), "a string → no merge");
    // targets keep what is left after cleaning; a ground clip keeps its method
    let g = sm::clean_merge(Some(&json!({
        "clips": [{ "id": "cl7", "shape": { "kind": "group", "id": "fg2" }, "mode": "ground", "targets": ["p1", 5],
            "grid": { "method": "kriging", "power": 0, "q": 150, "acc": -1 } }]
    })))
    .expect("a merge");
    assert_eq!(g["clips"][0]["mode"], json!("ground"));
    assert_eq!(g["clips"][0]["targets"], json!(["p1"]));
    let grid = &g["clips"][0]["grid"];
    assert_eq!(grid["method"], json!("kriging"), "the method is kept");
    assert_eq!(grid.get("q").and_then(Value::as_f64), Some(100.0), "cleanAreaGrid clamps q");
    assert!(grid.get("power").is_none() && grid.get("acc").is_none(), "power 0 and acc below 0 are dropped");
    assert_eq!(sm::clean_area_grid(Some(&json!({ "method": "metric-mean" }))), None, "a metric is not a height method");
    assert_eq!(sm::clean_area_grid(Some(&json!({ "method": "krigerr" }))), None, "the kriging error is not a height method");
    let abos = sm::clean_area_grid(Some(&json!({ "method": "abos", "power": 2, "q": 3, "acc": 0 }))).expect("abos");
    assert_eq!(js_stringify(&abos), r#"{"method":"abos","power":2,"q":3,"acc":0}"#, "all the options stay");
    assert_eq!(sm::AREA_METHODS.len(), 12);
    assert!(sm::AREA_METHODS.contains(&"natural") && !sm::AREA_METHODS.contains(&"krigerr"));
}

#[test]
fn order_sorts_items_lowest_first_and_open_lines_last() {
    let items = vec![
        json!({ "id": "p1", "kind": "pad" }),
        json!({ "id": "p2", "kind": "pad" }),
        json!({ "id": "b1", "kind": "breakline" }),
        json!({ "id": "p3", "kind": "pad" }),
    ];
    let merge = json!({ "order": { "p1": 1, "p2": -1, "p3": 1 }, "clips": [] });
    assert_eq!(sm::order_of(&merge, "p1"), 1.0);
    assert_eq!(sm::order_of(&merge, "p9"), 0.0);
    assert_eq!(sm::order_of(&json!({}), "p1"), 0.0);
    let s = sm::sort_items(&items, &merge);
    let ids: Vec<&str> = s.iter().map(|x| x["id"].as_str().unwrap_or("")).collect();
    assert_eq!(ids, vec!["p2", "p1", "p3", "b1"], "lowest order first, stable ties, open lines last");
    let same = sm::sort_items(&items, &json!({ "order": {}, "clips": [] }));
    let same_ids: Vec<&str> = same.iter().map(|x| x["id"].as_str().unwrap_or("")).collect();
    assert_eq!(same_ids, vec!["p1", "p2", "b1", "p3"], "no order: the items stay as they were");
}

#[test]
fn clips_that_apply_to_an_item() {
    let merge = json!({ "clips": [
        { "id": "cl1", "mode": "out", "shape": { "kind": "parcel", "id": "r1" }, "targets": null },
        { "id": "cl2", "mode": "in", "shape": { "kind": "pad", "id": "p2" }, "targets": ["p1"] },
        { "id": "cl3", "mode": "ground", "shape": { "kind": "pad", "id": "p3" }, "targets": null },
        { "id": "cl4", "mode": "out", "shape": { "kind": "pad", "id": "p1" }, "targets": null }
    ] });
    let shape = |_: &Value| Some(sq(0.0, 0.0, 10.0, 10.0));
    let c = sm::clips_for(&merge, "p1", &shape, &[]).expect("clips");
    assert_eq!(c.ids, vec!["cl1", "cl2"], "own outline and ground-only clips are skipped");
    assert_eq!(c.keep.len(), 1);
    assert_eq!(c.out.len(), 1);
    // a group's line id is cut by the group's clips too
    let merge2 = json!({ "clips": [{ "id": "cl5", "mode": "out", "shape": { "kind": "group", "id": "fg1" }, "targets": ["f1"] }] });
    assert!(sm::clips_for(&merge2, "f1", &shape, &[]).is_some(), "the line is a target itself");
    assert!(sm::clips_for(&merge2, "f2", &shape, &["f1".to_string()]).is_some(), "a line in the targeted group is cut too");
    assert!(sm::clips_for(&merge2, "f2", &shape, &[]).is_none(), "another line is not");
    // a shape with no area, or one that is gone, is skipped; no clip at all → null
    let zero = |_: &Value| Some(sq(0.0, 0.0, 0.0, 0.0));
    assert!(sm::clips_for(&merge, "p1", &zero, &[]).is_none(), "a zero-area shape is no clip");
    let none = |_: &Value| None;
    assert!(sm::clips_for(&merge, "p1", &none, &[]).is_none(), "a shape that is gone is no clip");
    assert!(sm::clips_for(&json!({}), "p1", &shape, &[]).is_none());
    // an object is never clipped by its own outline
    let own = json!({ "clips": [{ "id": "cl1", "shape": { "kind": "pad", "id": "p1" }, "mode": "out", "targets": null }] });
    assert!(sm::clips_for(&own, "p1", &|_| Some(sq(0.0, 0.0, 1.0, 1.0)), &[]).is_none());
    // cleanMerge test: clipsFor on the cleaned form gives the JSON shape
    let j = c.j();
    assert_eq!(j["ids"], json!(["cl1", "cl2"]));
    assert_eq!(j["out"][0].as_array().map(Vec::len), Some(4));
}

#[test]
fn keyhole_reads_a_hole_as_outside() {
    let ring = sm::keyhole(&[sq(0.0, 0.0, 10.0, 10.0), rev(sq(4.0, 4.0, 6.0, 6.0))]);
    near(area(&ring), 96.0, 1e-9, "keyhole area 100 − 4 = 96");
    assert!(!tin::point_in_poly(5.0, 5.0, &ring), "the hole is outside");
    assert!(tin::point_in_poly(2.0, 5.0, &ring), "left of the hole is inside");
    assert!(tin::point_in_poly(8.0, 5.0, &ring), "right of the hole is inside");
    assert!(tin::point_in_poly(5.0, 8.0, &ring), "above the hole is inside");
}

#[test]
fn line_runs_cut_at_an_outline() {
    let ring = sq(0.0, 0.0, 10.0, 10.0);
    let line = vec![pz(-5.0, 5.0, 0.0), pz(15.0, 5.0, 20.0)];
    let keep = |x: f64, y: f64| tin::point_in_poly(x, y, &ring);
    let runs = sm::split_runs(&line, std::slice::from_ref(&ring), &keep, sm::SplitOpts::default());
    assert_eq!(runs.len(), 1, "one run inside the outline");
    assert_eq!(runs[0].len(), 2);
    near(runs[0][0].x, 0.0, 1e-9, "cut at x = 0");
    near(runs[0][0].z.unwrap_or(f64::NAN), 5.0, 1e-9, "its own elevation there (a quarter along)");
    near(runs[0][1].x, 10.0, 1e-9, "cut at x = 10");
    near(runs[0][1].z.unwrap_or(f64::NAN), 15.0, 1e-9, "its own elevation there (three quarters along)");
    let outside = |x: f64, y: f64| !tin::point_in_poly(x, y, &ring);
    let out = sm::split_runs(&line, std::slice::from_ref(&ring), &outside, sm::SplitOpts { trim: 0.05, hit: None });
    assert_eq!(out.len(), 2, "two runs outside");
    near(out[0][1].x, -0.05, 1e-9, "the old ground's lines stop 0.05 short of a new outline");
    near(out[1][0].x, 10.05, 1e-9, "and 0.05 short on the other side");
    // the hit listener hears each cut at the edge of a kept piece (with no trim)
    let mut hits: Vec<(usize, f64, f64)> = Vec::new();
    let mut f = |c: &sm::Cross, p: &PZ| hits.push((c.e, p.z.unwrap_or(f64::NAN), p.x));
    let _ = sm::split_runs(&line, std::slice::from_ref(&ring), &keep, sm::SplitOpts { trim: 0.0, hit: Some(&mut f) });
    assert_eq!(hits.len(), 2, "both ends of the kept run");
    assert_eq!(hits[0].0, 3, "the ring's last edge at x = 0");
    near(hits[0].1, 5.0, 1e-9, "the cut end keeps its elevation");
    assert_eq!(hits[1].0, 1, "the ring's second edge at x = 10");
    near(hits[1].1, 15.0, 1e-9, "the other cut end");
}

#[test]
fn edges_without_the_clip_steps() {
    let flat = surf(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], &[[0.0, 1.0, 2.0], [0.0, 2.0, 3.0]]);
    let edges = sm::edges_no_walls(&flat, 0.03);
    assert_eq!(edges.len(), 10, "five undirected edges of the square");
    assert!(edges.as_chunks::<2>().0.iter().any(|c| c[0] == 0 && c[1] == 2), "the shared diagonal stays");
    assert!(sm::edges_no_walls(&flat, 100.0).is_empty(), "a wall above every height drops every edge");
    let thin = surf(&[(0.0, 0.0), (10.0, 0.0), (5.0, 0.001)], &[[0.0, 1.0, 2.0]]);
    assert!(sm::edges_no_walls(&thin, 0.03).is_empty(), "a triangle with a 0.001 height is a wall: its edges are dropped");
    let both = surf(&[(0.0, 0.0), (10.0, 0.0), (5.0, 10.0), (5.0, 0.001)], &[[0.0, 1.0, 2.0], [0.0, 1.0, 3.0]]);
    let e = sm::edges_no_walls(&both, 0.03);
    assert_eq!(e.len(), 6, "the solid triangle's edges stay; the thin one's own edges go");
    assert!(e.as_chunks::<2>().0.iter().any(|c| c[0] == 0 && c[1] == 1), "the edge shared with the solid triangle stays");
}

#[test]
fn ownership_and_what_is_still_drawn() {
    let regions = vec![Some(sq(0.0, 0.0, 10.0, 10.0)), Some(sq(4.0, 4.0, 6.0, 6.0)), None, Some(sq(20.0, 20.0, 30.0, 30.0))];
    let owners = vec![0usize, 1, 2, 0];
    let o = sm::owned(&regions, &owners, 0, &|k| k == 1);
    assert_eq!(o.mine.len(), 2, "item 0 owns its two outlines");
    assert_eq!(o.later.len(), 1, "item 1 is on top of it");
    let o2 = sm::owned(&regions, &owners, 0, &|_| false);
    assert!(o2.later.is_empty(), "an unlisted item is not drawn later");
    let line = vec![pz(-5.0, 5.0, 0.0), pz(15.0, 5.0, 20.0)];
    let own = vec![sq(0.0, 0.0, 10.0, 10.0)];
    let later = vec![sq(4.0, 4.0, 6.0, 6.0)];
    let runs = sm::visible_runs(&line, false, Some(&own), &later);
    assert_eq!(runs.len(), 2, "the part under the later item is taken away");
    near(runs[0][0].x, 0.0, 1e-9, "first run starts at the own outline");
    near(runs[0][1].x, 4.0, 1e-9, "first run ends where the later item starts");
    near(runs[1][0].x, 6.0, 1e-9, "second run starts after the later item");
    near(runs[1][1].x, 10.0, 1e-9, "second run ends at the own outline");
    let whole = sm::visible_runs(&line, false, None, &[]);
    assert_eq!(whole.len(), 1);
    assert_eq!(whole[0].len(), 2, "nothing overlaps: the line is whole");
    let closed = vec![pz(0.0, 0.0, 0.0), pz(10.0, 0.0, 0.0), pz(10.0, 10.0, 0.0)];
    let c = sm::visible_runs(&closed, true, None, &[]);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].len(), 4, "a closed line gets its first point again");
    // a clipped breakline keeps the runs inside a keep shape and outside a cut shape
    let pt = json!({ "breaklines": [{ "name": "day", "pts": [{ "x": -5, "y": 5, "z": 0 }, { "x": 15, "y": 5, "z": 20 }] }], "info": { "a": 1 } });
    let clip = sm::Clips { keep: vec![sq(0.0, 0.0, 10.0, 10.0)], out: vec![], ids: vec!["cl1".into()] };
    let res = sm::clip_breaklines(&pt, &clip);
    let bl = res["breaklines"].as_array().cloned().unwrap_or_default();
    assert_eq!(bl.len(), 1, "one run inside the keep shape");
    assert_eq!(bl[0]["name"], json!("day"));
    near(bl[0]["pts"][0]["x"].as_f64().unwrap_or(f64::NAN), 0.0, 1e-9, "cut at x = 0");
    near(bl[0]["pts"][1]["x"].as_f64().unwrap_or(f64::NAN), 10.0, 1e-9, "cut at x = 10");
    assert_eq!(res["info"]["clip"]["by"], json!(["cl1"]));
    assert_eq!(res["info"]["a"], json!(1), "the earlier info is kept");
    let clip2 = sm::Clips { keep: vec![], out: vec![sq(4.0, 4.0, 6.0, 6.0)], ids: vec!["cl2".into()] };
    let res2 = sm::clip_breaklines(&pt, &clip2);
    let bl2 = res2["breaklines"].as_array().cloned().unwrap_or_default();
    assert_eq!(bl2.len(), 2, "a cut shape splits the line");
    near(bl2[0]["pts"][1]["x"].as_f64().unwrap_or(f64::NAN), 4.0, 1e-9, "first run ends at x = 4");
    near(bl2[1]["pts"][0]["x"].as_f64().unwrap_or(f64::NAN), 6.0, 1e-9, "second run starts at x = 6");
}
