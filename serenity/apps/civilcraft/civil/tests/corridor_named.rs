//! 0.11 SU.1941 (test-civilcraft-roads11.mjs): a corridor's named values by station (the table kept in the project,
//! `namedAt` over the use's own params in the template sweep, the row ends as sections, a change regrades) and the
//! assembly `noEnd` sides (0.13.2 #2564) in the simple corridor (the daylight stays at the edge, flat).

use cc_civil::corridor;
use cc_civil::points::Pt;
use cc_civil::project::Project;
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
}
fn template_record(id: &str, from: &str) -> Value {
    let ex = cc_civil::templates::example_templates("ft");
    let mut t = ex.iter().find(|t| t["id"] == json!(format!("ex-{from}"))).expect("the example template").clone();
    t["id"] = json!(id);
    t["source"] = json!("project");
    t
}
fn project(corridor: Value) -> Project {
    let mut p = Project::new();
    let mut pts: Vec<Pt> = Vec::new();
    let mut n = 1;
    for x in (-100..=1300).step_by(25) {
        for y in (-300..=300).step_by(25) {
            pts.push(Pt { n: n.to_string(), x: f64::from(x), y: f64::from(y), z: Some(100.0), d: "G".into(), blk: None });
            n += 1;
        }
    }
    p.set_points(pts, "ground");
    let tp1 = template_record("tp1", "lanes");
    let tp3 = template_record("tp3", "daylight");
    p.change("road", &mut |s| {
        s["templates"] = json!([tp1.clone(), tp3.clone()]);
        s["seq"] = json!(30);
        s["alignments"] = json!([{
            "id": "a1", "name": "Road", "start": 0,
            "pis": [{ "x": 0, "y": 0, "r": 0 }, { "x": 1000, "y": 0, "r": 0 }],
            "pvis": [{ "sta": 0, "z": 103, "L": 0 }, { "sta": 1000, "z": 103, "L": 0 }],
            "corridor": corridor.clone()
        }]);
    });
    p
}
fn side_points(p: &mut Project, side: &str, sta: f64) -> Vec<Value> {
    let g = p.graded();
    let it = g.items.iter().find(|i| i.id == json!("a1")).expect("the graded corridor");
    it.info["sections"]
        .as_array()
        .expect("sections")
        .iter()
        .find(|s| s["sta"].as_f64() == Some(sta))
        .unwrap_or_else(|| panic!("no section at {sta}"))[side]
        .as_array()
        .expect("the side points")
        .clone()
}
fn eop_offset(p: &mut Project, side: &str, sta: f64) -> f64 {
    let pts = side_points(p, side, sta);
    let eop = pts.iter().find(|q| q["code"] == json!("EOP")).expect("an EOP");
    eop["y"].as_f64().expect("y").abs()
}
fn has_section(p: &mut Project, sta: f64) -> bool {
    let g = p.graded();
    let it = g.items.iter().find(|i| i.id == json!("a1")).expect("the graded corridor");
    it.info["sections"].as_array().expect("sections").iter().any(|s| s["sta"].as_f64() == Some(sta))
}

#[test]
fn the_named_values_by_station_move_the_eop_and_add_sections() {
    let corridor = json!({
        "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
        "regions": [{ "from": 0,
            "L": { "uses": [{ "tpl": "tp1" }], "end": { "tpl": "tp3" } },
            "R": { "uses": [{ "tpl": "tp1" }], "end": { "tpl": "tp3" } } }],
        "named": [{ "key": "w", "rows": [{ "sta0": 200, "sta1": 400, "v0": 12, "v1": 16 }] }]
    });
    let mut p = project(corridor);
    {
        let g = p.graded();
        let it = g.items.iter().find(|i| i.id == json!("a1")).expect("the graded corridor");
        assert!(it.problems.is_empty(), "the corridor builds, no problems: {:?}", it.problems);
    }
    near(eop_offset(&mut p, "R", 100.0), 12.0, 1e-9, "before the table: the template's own 12");
    near(eop_offset(&mut p, "R", 300.0), 14.0, 1e-9, "at 300: 14 on the right");
    near(eop_offset(&mut p, "L", 300.0), 14.0, 1e-9, "and on the left");
    near(eop_offset(&mut p, "R", 400.0), 16.0, 1e-9, "at the stop: 16");
    near(eop_offset(&mut p, "R", 800.0), 16.0, 1e-9, "after it: 16 held");
    assert!(has_section(&mut p, 200.0) && has_section(&mut p, 400.0), "the row's end stations are sections");
    assert_eq!(
        p.state["alignments"][0]["corridor"]["named"],
        json!([{ "key": "w", "rows": [{ "sta0": 200, "sta1": 400, "v0": 12, "v1": 16 }] }]),
        "the table is kept in the project state"
    );
    // a change of the table regrades the corridor
    p.change("table", &mut |s| {
        s["alignments"][0]["corridor"]["named"][0]["rows"][0]["v1"] = json!(20);
    });
    near(eop_offset(&mut p, "R", 400.0), 20.0, 1e-9, "the changed stop moves the EOP at 400");
}

#[test]
fn the_assembly_reads_named_only_with_regions_and_its_no_end_sides() {
    let ex = cc_civil::templates::example_templates("ft");
    let tp1 = ex.iter().find(|t| t["id"] == json!("ex-lanes")).expect("ex-lanes").clone();
    let named = json!([{ "key": "w", "rows": [{ "sta0": 200, "sta1": 400, "v0": 12, "v1": 16 }] }]);
    // no regions: the named table is dropped (as cleanCorridor keeps it only with regions)
    let bare = corridor::read_assembly(&json!({ "named": named, "noEnd": { "L": true, "R": false } }), "ft");
    assert!(bare.named.is_empty(), "no regions → no named values");
    assert!(bare.no_end_l && !bare.no_end_r, "noEnd keeps only the sides that are true");
    assert_eq!(bare.units, "ft", "the units follow the project (the noEnd epsilon)");
    // with a template and region the table is cleaned and kept
    let with = corridor::read_assembly(
        &json!({
            "templates": [tp1],
            "regions": [{ "from": 0, "L": { "uses": [{ "tpl": "ex-lanes" }] } }],
            "named": [{ "key": "w", "rows": [{ "sta0": 400, "sta1": 200, "v0": 12, "v1": 16 }] }, { "key": "Bad Key", "rows": [] }],
            "noEnd": { "L": "yes", "R": true }
        }),
        "ft",
    );
    assert_eq!(
        Value::Array(with.named.clone()),
        json!([{ "key": "w", "rows": [{ "sta0": 400.0, "sta1": 400.0, "v0": 12.0, "v1": 16.0 }] }]),
        "cleaned: the stop before the start is a point"
    );
    assert!(!with.no_end_l && with.no_end_r, "only the exact true side is kept");

    // the simple corridor path: noEnd L stops at the edge (flat, eps out); the right still casts to the ground
    let mut p =
        project(json!({ "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
        "noEnd": { "L": true } }));
    let l = side_points(&mut p, "L", 500.0);
    let r = side_points(&mut p, "R", 500.0);
    let (cl, eop, sh, dl) = (&l[0], &l[1], &l[2], &l[3]);
    assert_eq!(dl["kind"], json!("flat"), "the left daylight is flat at the edge: {dl}");
    let gap = (dl["x"].as_f64().unwrap() - sh["x"].as_f64().unwrap()).hypot(dl["y"].as_f64().unwrap() - sh["y"].as_f64().unwrap());
    near(gap, 0.01, 1e-9, "the edge point sits eps (ft) beyond the last point");
    near(dl["z"].as_f64().unwrap(), sh["z"].as_f64().unwrap(), 1e-12, "at the last point's height");
    near(sh["z"].as_f64().unwrap(), eop["z"].as_f64().unwrap() - 4.0 * 0.04, 1e-9, "the shoulder falls at 4 %");
    near(eop["z"].as_f64().unwrap(), cl["z"].as_f64().unwrap() - 12.0 * 0.02, 1e-9, "the lane at 2 %");
    let rdl = &r[3];
    assert_ne!(rdl["kind"], json!("flat"), "the right side has its daylight: {rdl}");
    let rgap = (rdl["x"].as_f64().unwrap() - r[2]["x"].as_f64().unwrap()).hypot(rdl["y"].as_f64().unwrap() - r[2]["y"].as_f64().unwrap());
    assert!(rgap > 0.1, "the right daylight reaches toward the ground: {rgap}");
}
