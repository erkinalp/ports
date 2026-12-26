//! The project-level point controls: compute_graded builds the corridor's CtlEnv, the template sweep applies a use's
//! control (the corridor's own alignment, an offset alignment of it, and the super-elevation table) and the corridor
//! item's `info.controls` reports it (the worked values of test-civilcraft-point-controls-1204.mjs).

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
fn project(ctl: Value, pc: Option<Value>, oa: Option<Value>) -> Project {
    let mut p = Project::new();
    let mut pts: Vec<Pt> = Vec::new();
    let mut n = 1;
    for x in (-100..=1200).step_by(100) {
        for y in (-200..=200).step_by(100) {
            pts.push(Pt { n: n.to_string(), x: f64::from(x), y: f64::from(y), z: Some(90.0), d: "G".into(), blk: None });
            n += 1;
        }
    }
    p.set_points(pts, "ground");
    let tp1 = template_record("tp1", "lanes");
    let tp3 = template_record("tp3", "daylight");
    let mut corridor = json!({ "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
        "regions": [{ "from": 0,
            "L": { "uses": [{ "tpl": "tp1", "ctl": ctl.clone() }], "end": { "tpl": "tp3" } },
            "R": { "uses": [{ "tpl": "tp1" }], "end": { "tpl": "tp3" } } }] });
    if let Some(r) = pc {
        corridor["pc"] = r;
    }
    p.change("road", &mut |s| {
        s["templates"] = json!([tp1.clone(), tp3.clone()]);
        s["seq"] = json!(30);
        s["alignments"] = json!([{ "id": "a1", "name": "Road", "start": 0,
            "pis": [{ "x": 0, "y": 0, "r": 0 }, { "x": 1000, "y": 0, "r": 0 }],
            "pvis": [{ "sta": 0, "z": 100, "L": 0 }, { "sta": 1000, "z": 100, "L": 0 }],
            "corridor": corridor.clone() }]);
        if let Some(o) = oa.clone() {
            s["offsetAlignments"] = json!([o]);
        }
    });
    p
}
fn eop(p: &mut Project, side: &str, sta: f64) -> (f64, f64) {
    let g = p.graded();
    let it = g.items.iter().find(|i| i.id == json!("a1")).expect("the graded corridor");
    let sec = it.info["sections"]
        .as_array()
        .expect("sections")
        .iter()
        .find(|s| s["sta"].as_f64() == Some(sta))
        .unwrap_or_else(|| panic!("no section at {sta}"));
    let cp = sec[side]
        .as_array()
        .expect("the side points")
        .iter()
        .find(|q| q["code"] == json!("EOP"))
        .unwrap_or_else(|| panic!("no EOP on {side} at {sta}"));
    (cp["y"].as_f64().unwrap(), cp["z"].as_f64().unwrap())
}
fn control_row(p: &mut Project, side: &str, code: &str, kind: &str) -> Value {
    let g = p.graded();
    let it = g.items.iter().find(|i| i.id == json!("a1")).expect("the graded corridor");
    it.info["controls"]
        .as_array()
        .expect("controls")
        .iter()
        .find(|r| r["side"] == json!(side) && r["code"] == json!(code) && r["type"] == json!(kind))
        .cloned()
        .unwrap_or_else(|| panic!("no control row {side} {code} {kind} in {}", it.info["controls"]))
}

#[test]
fn the_corridors_own_alignment_control() {
    let mut p = project(json!({ "EOP": { "a": { "hz": true, "vt": true, "ho": -10, "vo": -0.5 } } }), None, None);
    eprintln!("regions={}", p.state["alignments"][0]["corridor"]["regions"]);
    eprintln!(
        "clean={:?}",
        cc_civil::point_controls::clean_ctl(p.state["alignments"][0]["corridor"]["regions"][0]["L"]["uses"][0].get("ctl"))
    );
    let (y, z) = eop(&mut p, "L", 500.0);
    near(y, 10.0, 1e-6, "the left EOP is 10 left of the centreline");
    near(z, 99.5, 1e-6, "0.5 below the profile");
    let row = control_row(&mut p, "L", "EOP", "a");
    assert_eq!(row["hz"], json!(true));
    assert_eq!(row["vt"], json!(true));
    assert!(row["n"].as_u64().unwrap() >= 20, "a row per section: {}", row["n"]);
    assert_eq!(row["nfb"], json!(0), "no fallbacks");
    assert!(row["used"].as_u64().unwrap() >= 20);
    // the right side is untouched
    let (ry, rz) = eop(&mut p, "R", 500.0);
    near(ry, -12.0, 1e-6, "the right EOP stays the template's");
    near(rz, 100.0 - 0.02 * 12.0, 1e-6, "at its own -2 % outward");
}

#[test]
fn an_offset_alignment_of_the_corridor_as_the_source() {
    let oa = json!({ "id": "oa1", "name": "Left edge", "parent": "a1", "hz": [{ "sta": 0, "off": -14 }, { "sta": 1000, "off": -20 }], "vt": [{ "sta": 0, "slope": 0.03 }] });
    let mut p = project(json!({ "EOP": { "a": { "src": "oa1", "hz": true, "vt": true, "ho": 1, "vo": 0.1 } } }), None, Some(oa));
    let (y, z) = eop(&mut p, "L", 500.0);
    near(y, 16.0, 1e-4, "at 500 the offset is -17, plus ho 1 → o 16");
    near(z, 99.59, 1e-4, "its profile 100 + 0.03×(-17) + 0.1");
    let (y0, z0) = eop(&mut p, "L", 0.0);
    near(y0, 13.0, 1e-4, "at 0: 13 out");
    near(z0, 99.68, 1e-4, "at 99.68");
    let row = control_row(&mut p, "L", "EOP", "a");
    assert_eq!(row["src"], json!("oa1"));
    assert_eq!(row["srcName"], json!("Left edge"));
    assert_eq!(row["nfb"], json!(0));
    assert_eq!(row["used"], row["n"]);
}

#[test]
fn the_super_elevation_table_wins_the_elevation() {
    let pc = json!({ "rates": [{ "key": "rl", "name": "Left", "rows": [{ "sta": 0, "v": 0.02 }, { "sta": 200, "v": 0.02 }, { "sta": 400, "v": -0.06 }] }] });
    let mut p = project(json!({ "EOP": { "s": { "rate": "rl" } } }), Some(pc), None);
    let (y, z) = eop(&mut p, "L", 300.0);
    near(y, 12.0, 1e-6, "the plan position stays the template's");
    near(z, 100.24, 1e-6, "the slope at 300 is -2 %, the left edge at -12: 100 + 0.24");
    let (_y, z900) = eop(&mut p, "L", 900.0);
    near(z900, 100.72, 1e-6, "held at -6 % after 400: 100 + 0.06×12");
    let row = control_row(&mut p, "L", "EOP", "s");
    assert_eq!(row["rate"], json!("rl"));
    assert_eq!(row["used"], row["n"]);
    near(row["minRate"].as_f64().unwrap(), -0.06, 1e-9, "the smallest rate it used");
    near(row["maxRate"].as_f64().unwrap(), 0.02, 1e-9, "and the largest");
    let (_yr, zr) = eop(&mut p, "R", 300.0);
    near(zr, 100.0 - 0.02 * 12.0, 1e-6, "the right side has no control");
}

#[test]
fn a_feature_line_template_control() {
    let mut p = Project::new();
    let mut pts: Vec<Pt> = Vec::new();
    let mut n = 1;
    for x in (0..=200).step_by(10) {
        for y in (0..=160).step_by(10) {
            pts.push(Pt { n: n.to_string(), x: f64::from(x), y: f64::from(y), z: Some(100.0), d: "G".into(), blk: None });
            n += 1;
        }
    }
    p.set_points(pts, "ground");
    let tp1 = template_record("tp1", "lanes");
    p.change("ft", &mut |s| {
        s["templates"] = json!([tp1.clone()]);
        s["features"] = json!([{ "id": "f1", "name": "Island", "pts": [{ "x": 20, "y": 80, "z": 101 }, { "x": 100, "y": 80, "z": 101 }], "closed": false, "use": "off" }]);
        s["featureTemplates"] = json!([{ "id": "ft1", "name": "Lanes of Island", "line": "f1", "tpl": "tp1", "side": "both", "on": true,
            "ctl": { "EOP": { "a": { "hz": true, "ho": -10 } } } }]);
    });
    let g = p.graded();
    let it = g.items.iter().find(|k| k.kind == "ftemplate" && k.id == json!("ft1")).expect("the graded feature template");
    let sec = it.info["sections"].as_array().expect("sections").iter().find(|s| s["sta"].as_f64() == Some(40.0)).expect("a section at 40");
    let eop_l = sec["L"].as_array().unwrap().iter().find(|q| q["code"] == json!("EOP")).unwrap();
    near(eop_l["y"].as_f64().unwrap(), 90.0, 1e-6, "the left EOP is 10 left of the feature line (y 80)");
    let row = {
        let rows = it.info["controls"].as_array().expect("controls rows");
        rows.iter().find(|r| r["side"] == json!("L") && r["code"] == json!("EOP") && r["type"] == json!("a")).cloned().expect("the L row")
    };
    assert_eq!(row["hz"], json!(true));
    assert_eq!(row["nfb"], json!(0), "the control followed on the left");
    let rrow = it.info["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["side"] == json!("R") && r["code"] == json!("EOP"))
        .cloned()
        .expect("the R row");
    assert!(rrow["nfb"].as_u64().unwrap() >= 1, "the right side asked 10 left by a right-side template crosses the line: a fallback");
}

#[test]
fn a_script_corridor_patch_control() {
    let pts: Vec<cc_civil::tin::ZPt> = (-100..=200)
        .step_by(100)
        .flat_map(|x| (-100..=100).step_by(100).map(move |y| cc_civil::tin::ZPt { x: f64::from(x), y: f64::from(y), z: Some(90.0) }))
        .collect();
    let surface = cc_civil::tin::build_surface(&pts, &[], None, 0.0).surface.expect("a surface");
    let mut reg = cc_civil::script::Registry::new();
    reg.put("S", surface);
    let al = cc_civil::alignment::build_alignment(
        &[
            cc_civil::alignment::Pi { x: 0.0, y: 0.0, r: 0.0, ..Default::default() },
            cc_civil::alignment::Pi { x: 100.0, y: 0.0, r: 0.0, ..Default::default() },
        ],
        0.0,
    );
    reg.put("A", al);
    let prof = cc_civil::profile::build_profile(&[
        cc_civil::profile::Pvi { sta: 0.0, z: 100.0, l: Some(0.0), k: None, r: 0.0 },
        cc_civil::profile::Pvi { sta: 100.0, z: 100.0, l: Some(0.0), k: None, r: 0.0 },
    ]);
    reg.put("P", prof);
    let asm = json!({ "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
        "templates": [template_record("tp1", "lanes")],
        "regions": [{ "from": 0,
            "L": { "uses": [{ "tpl": "tp1", "ctl": { "EOP": { "a": { "hz": true, "ho": -10 } } } }], "end": null },
            "R": { "uses": [{ "tpl": "tp1" }], "end": null } }] });
    let args = [json!("S"), json!("A"), json!("P"), asm];
    let call = cc_civil::script::Call { op: "corridor.patch", args: &args, as_name: None, this: None };
    let res = cc_civil::script_ops2::handle(&mut reg, &call).expect("the corridor.patch op").expect("a result");
    let sec =
        res["info"]["sections"].as_array().expect("sections").iter().find(|s| s["sta"].as_f64() == Some(50.0)).expect("a section at 50");
    let eop = sec["L"].as_array().unwrap().iter().find(|q| q["code"] == json!("EOP")).unwrap();
    near(eop["y"].as_f64().unwrap(), 10.0, 1e-6, "the script corridor's left EOP is 10 left of the alignment");
    let rows = res["info"]["controls"].as_array().expect("controls rows");
    let row = rows.iter().find(|r| r["side"] == json!("L") && r["code"] == json!("EOP")).expect("the L row");
    assert_eq!(row["nfb"], json!(0), "the script op's env let the control follow");
}
