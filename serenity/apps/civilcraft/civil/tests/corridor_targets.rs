//! corridor.js's WL.25 targets (0.6 WL.25) and target-lines.js (0.13.2 #2598): a corridor's targets resolved from a
//! feature line / an alignment / an offset alignment, applied in the simple path (width / elevation of the EOP and the
//! shoulder), the parts path and the template sweep (`u.targets` → `u.lines`), the counts in `info.targets`, and the
//! target-lines helpers.

use cc_civil::points::Pt;
use cc_civil::project::Project;
use cc_civil::target_lines::{seg_of, target_ids};
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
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
    let ex = cc_civil::templates::example_templates("ft");
    let mut tp1 = ex.iter().find(|t| t["id"] == json!("ex-lanes")).expect("ex-lanes").clone();
    tp1["id"] = json!("tp1");
    tp1["source"] = json!("project");
    let mut tp3 = ex.iter().find(|t| t["id"] == json!("ex-daylight")).expect("ex-daylight").clone();
    tp3["id"] = json!("tp3");
    tp3["source"] = json!("project");
    p.change("road", &mut |s| {
        s["templates"] = json!([tp1.clone(), tp3.clone()]);
        s["seq"] = json!(30);
        s["features"] = json!([
            { "id": "f1", "name": "Edge line", "pts": [{ "x": -50, "y": 20, "z": 102 }, { "x": 1050, "y": 20, "z": 102 }], "closed": false, "use": "off" },
            { "id": "f2", "name": "Shoulder line", "pts": [{ "x": -50, "y": 30, "z": 101 }, { "x": 1050, "y": 30, "z": 101 }], "closed": false, "use": "off" }
        ]);
        s["alignments"] = json!([
            { "id": "a1", "name": "Road", "start": 0,
              "pis": [{ "x": 0, "y": 0, "r": 0 }, { "x": 1000, "y": 0, "r": 0 }],
              "pvis": [{ "sta": 0, "z": 103, "L": 0 }, { "sta": 1000, "z": 103, "L": 0 }],
              "corridor": corridor.clone() },
            { "id": "a2", "name": "Target elev", "start": 0,
              "pis": [{ "x": 0, "y": 20, "r": 0 }, { "x": 1000, "y": 20, "r": 0 }],
              "pvis": [{ "sta": 0, "z": 101, "L": 0 }, { "sta": 1000, "z": 101, "L": 0 }] }
        ]);
    });
    p
}
fn item(p: &mut Project) -> Value {
    let g = p.graded();
    let it = g.items.iter().find(|i| i.id == json!("a1")).expect("the graded corridor");
    assert!(it.problems.is_empty(), "the corridor builds: {:?}", it.problems);
    it.info.clone()
}
fn section(info: &Value, sta: f64) -> Value {
    info["sections"]
        .as_array()
        .expect("sections")
        .iter()
        .find(|s| s["sta"].as_f64() == Some(sta))
        .cloned()
        .unwrap_or_else(|| panic!("no section at {sta}"))
}
fn off(q: &Value, cl: &Value) -> f64 {
    (q["x"].as_f64().unwrap() - cl["x"].as_f64().unwrap()).hypot(q["y"].as_f64().unwrap() - cl["y"].as_f64().unwrap())
}

#[test]
fn simple_corridor_targets_move_the_eop_and_count() {
    let mut p = project(json!({
        "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
        "targets": [
            { "side": "L", "what": "width", "part": "eop", "from": { "kind": "feature", "id": "f1" } },
            { "side": "L", "what": "elev", "part": "eop", "from": { "kind": "alignment", "id": "a2" } }
        ]
    }));
    let info = item(&mut p);
    let s = section(&info, 500.0);
    let l = s["L"].as_array().expect("left points");
    let cl = &l[0];
    let eop = &l[1];
    near(off(eop, cl), 20.0, 1e-6, "the width target puts the left EOP at the feature line (20 out)");
    near(eop["z"].as_f64().unwrap(), 101.0, 1e-6, "the elevation target gives it the alignment profile's 101");
    let r = s["R"].as_array().expect("right points");
    near(off(&r[1], &r[0]), 12.0, 1e-9, "the right side keeps the assembly's 12");
    near(r[1]["z"].as_f64().unwrap(), 103.0 - 12.0 * 0.02, 1e-9, "and its own 2 % fall");
    let rows = info["targets"].as_array().expect("targets");
    assert_eq!(rows.len(), 2, "two targets: {rows:?}");
    let w = rows.iter().find(|g| g["what"] == json!("width")).expect("the width row");
    assert_eq!(w["missing"], json!(false));
    assert_eq!(w["found"], w["of"], "every section found the feature line");
    assert!(w["found"].as_u64().unwrap() > 10, "over the sections: {}", w["found"]);
    assert!(w.get("line").is_none(), "the line is left out of the report");
    let e = rows.iter().find(|g| g["what"] == json!("elev")).expect("the elev row");
    assert_eq!(e["missing"], json!(false));
    assert_eq!(e["found"], e["of"], "every section found the alignment line's elevation");
}

#[test]
fn a_missing_target_line_is_a_note_and_the_corridor_still_builds() {
    let mut p = project(json!({
        "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
        "targets": [{ "side": "L", "what": "width", "part": "eop", "from": { "kind": "feature", "id": "f9" } }]
    }));
    let info = item(&mut p);
    let s = section(&info, 500.0);
    let l = s["L"].as_array().expect("left points");
    near(off(&l[1], &l[0]), 12.0, 1e-9, "the gone feature leaves the assembly's own 12");
    let row = &info["targets"].as_array().unwrap()[0];
    assert_eq!(row["missing"], json!(true), "the target without a line is a note: {row}");
    assert_eq!(row["found"], json!(0));
    assert_eq!(row["of"], json!(0));
}

#[test]
fn parts_and_template_uses_take_their_targets() {
    // parts: a width target on the EOP and an elevation target on the shoulder
    let mut p = project(json!({
        "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
        "parts": { "L": [{ "type": "lane", "w": 12, "slope": 0.02 }, { "type": "shoulder", "w": 4, "slope": 0.04 }],
                   "R": [{ "type": "lane", "w": 12, "slope": 0.02 }, { "type": "shoulder", "w": 4, "slope": 0.04 }] },
        "targets": [
            { "side": "L", "what": "width", "part": "eop", "from": { "kind": "feature", "id": "f1" } },
            { "side": "L", "what": "elev", "part": "sh", "from": { "kind": "feature", "id": "f2" } }
        ]
    }));
    let info = item(&mut p);
    let s = section(&info, 500.0);
    let l = s["L"].as_array().expect("left det");
    let by: std::collections::HashMap<String, Value> =
        l.iter().filter_map(|q| q["code"].as_str().map(|c| (c.to_string(), q.clone()))).collect();
    near(off(&by["EOP"], &l[0]), 20.0, 1e-6, "the lane run ends at the width target (20 out)");
    near(by["SH"]["z"].as_f64().unwrap(), 101.0, 1e-6, "the shoulder takes the elevation target's 101");
    assert_eq!(info["targets"].as_array().unwrap().len(), 2);
    assert_eq!(info["targets"][0]["found"], info["targets"][0]["of"]);

    // template use: u.targets { EOP: feature } → u.lines → hit in evalTemplate
    let mut q = project(json!({
        "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
        "regions": [{ "from": 0,
            "L": { "uses": [{ "tpl": "tp1", "targets": { "EOP": { "kind": "feature", "id": "f1" } } }], "end": { "tpl": "tp3" } },
            "R": { "uses": [{ "tpl": "tp1" }], "end": { "tpl": "tp3" } } }]
    }));
    let qi = item(&mut q);
    let qs = section(&qi, 500.0);
    let ql = qs["L"].as_array().expect("left det");
    let eop = ql.iter().find(|q| q["code"] == json!("EOP")).expect("the left EOP");
    near(off(eop, &ql[0]), 20.0, 1e-6, "the use's target moves its EOP to the feature line");
    let qr = qs["R"].as_array().expect("right det");
    let reop = qr.iter().find(|q| q["code"] == json!("EOP")).expect("the right EOP");
    near(off(reop, &qr[0]), 12.0, 1e-9, "the right use has no target: the template's 12");
}

#[test]
fn target_lines_helpers() {
    assert!((seg_of(1000.0, "ft") - 10.0).abs() < 1e-12, "a short alignment's chord is 10 ft");
    assert!((seg_of(80000.0, "ft") - 20.0).abs() < 1e-12, "a long one is len / 4000");
    assert!((seg_of(1000.0, "m") - 3.0).abs() < 1e-12, "3 m in metres");
    assert!((seg_of(20000.0, "m") - 5.0).abs() < 1e-12);
    let c = json!({
        "targets": [{ "from": { "kind": "alignment", "id": "a2" } }, { "from": { "kind": "feature", "id": "f1" } }],
        "regions": [{ "L": { "uses": [{ "targets": { "EOP": { "kind": "offset", "id": "oa3" }, "X": { "kind": "alignment", "id": "a2" } } }], "end": null } }]
    });
    assert_eq!(target_ids(Some(&c)), vec!["a2".to_string(), "oa3".to_string()], "the unique alignment / offset ids in order");
    assert!(target_ids(None).is_empty());
}
