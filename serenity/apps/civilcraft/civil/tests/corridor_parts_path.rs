//! corridor.js's parts path in corridorPatch (0.7 D7.35): an urban left side and a rural right side by hand
//! (test-civilcraft-assembly.mjs), the parts corridor equal to the simple one, the per-side daylight cut / fill parts,
//! and `noEnd` on the parts path.

use cc_civil::points::Pt;
use cc_civil::project::Project;
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
}
fn project(corridor: Value, z: f64) -> Project {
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
    p.change("road", &mut |s| {
        s["alignments"] = json!([{
            "id": "a1", "name": "Road", "start": 0,
            "pis": [{ "x": 0, "y": 0, "r": 0 }, { "x": 1000, "y": 0, "r": 0 }],
            "pvis": [{ "sta": 0, "z": z, "L": 0 }, { "sta": 1000, "z": z, "L": 0 }],
            "corridor": corridor.clone()
        }]);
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
fn by_code(det: &[Value]) -> std::collections::HashMap<String, Value> {
    det.iter().filter_map(|q| q["code"].as_str().map(|c| (c.to_string(), q.clone()))).collect()
}
fn off(q: &Value, cl: &Value) -> f64 {
    (q["x"].as_f64().unwrap() - cl["x"].as_f64().unwrap()).hypot(q["y"].as_f64().unwrap() - cl["y"].as_f64().unwrap())
}

#[test]
fn an_urban_left_side_and_a_rural_right_side_by_hand() {
    let urban = json!([
        { "type": "lane", "w": 12, "slope": 0.02 }, { "type": "lane", "w": 12, "slope": 0.02 },
        { "type": "gutter", "w": 2, "slope": 0.08 }, { "type": "curb", "h": 0.5, "w": 0.5, "drop": 0 },
        { "type": "strip", "w": 5, "slope": -0.02 }, { "type": "walk", "w": 5, "slope": -0.02 },
        { "type": "daylight", "cut": 2, "fill": 3 }
    ]);
    let rural = json!([
        { "type": "lane", "w": 12, "slope": 0.02 }, { "type": "shoulder", "w": 4, "slope": 0.04 },
        { "type": "daylight", "cut": 2, "fill": 3 }
    ]);
    let mut p = project(
        json!({ "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
            "parts": { "L": urban, "R": rural } }),
        103.0,
    );
    let info = item(&mut p);
    let s = section(&info, 500.0);
    let l = s["L"].as_array().expect("left det");
    let codes: Vec<String> = l.iter().filter_map(|q| q["code"].as_str().map(str::to_string)).collect();
    assert_eq!(codes.join(","), "CL,LANE,EOP,FL,TOC,BOC,STRIP,WALK,DL", "left codes");
    let cl = l[0].clone();
    let by = by_code(l);
    near(off(&by["LANE"], &cl), 12.0, 1e-9, "first lane out to 12");
    near(by["LANE"]["z"].as_f64().unwrap(), 102.76, 1e-9, "at 2 %: 102.76");
    near(off(&by["EOP"], &cl), 24.0, 1e-9, "edge of pavement 24 ft out");
    near(by["EOP"]["z"].as_f64().unwrap(), 102.52, 1e-9, "102.52");
    near(off(&by["FL"], &cl), 26.0, 1e-9, "gutter flowline at 26");
    near(by["FL"]["z"].as_f64().unwrap(), 102.36, 1e-9, "the pan falls 8 %: 102.36");
    near(off(&by["TOC"], &cl), 26.01, 1e-9, "top of curb a hair out of plumb");
    near(by["TOC"]["z"].as_f64().unwrap(), 102.86, 1e-9, "0.5 ft above the flowline");
    near(off(&by["BOC"], &cl), 26.51, 1e-9, "back of curb 0.5 ft on");
    near(by["BOC"]["z"].as_f64().unwrap(), 102.86, 1e-9, "level");
    near(off(&by["STRIP"], &cl), 31.51, 1e-9, "the strip 5 ft");
    near(by["STRIP"]["z"].as_f64().unwrap(), 102.96, 1e-9, "rising 2 % away from the road");
    near(off(&by["WALK"], &cl), 36.51, 1e-9, "the walk 5 ft more");
    near(by["WALK"]["z"].as_f64().unwrap(), 103.06, 1e-9, "103.06");
    near(off(&by["DL"], &cl), 36.51 + 3.0 * 3.06, 1e-6, "the 3:1 fill slope daylights 9.18 ft out");
    near(by["DL"]["z"].as_f64().unwrap(), 100.0, 1e-6, "on the ground");
    // right side: rural
    let r = s["R"].as_array().expect("right det");
    let rcl = r[0].clone();
    let rb = by_code(r);
    near(off(&rb["EOP"], &rcl), 12.0, 1e-9, "right: one 12 ft lane");
    near(rb["EOP"]["z"].as_f64().unwrap(), 102.76, 1e-9, "its edge 102.76");
    near(rb["SH"]["z"].as_f64().unwrap(), 102.76 - 4.0 * 0.04, 1e-9, "a 4 ft shoulder at 4 %");
    let dl_gap = off(&rb["DL"], &rb["SH"]);
    near(dl_gap, 3.0 * (rb["SH"]["z"].as_f64().unwrap() - 100.0), 1e-6, "right daylight at 3:1");
    // a line for every other code (FL_L, TOC_L, WALK_L ...)
    let lines = info["lines"].as_object().expect("lines");
    for k in ["CL_L", "FL_L", "TOC_L", "BOC_L", "STRIP_L", "WALK_L", "LANE_L", "SH_R", "EOP_R", "DL_R"] {
        assert!(lines.contains_key(k), "line {k} in {}", lines.keys().cloned().collect::<Vec<_>>().join(","));
    }
}

#[test]
fn the_same_corridor_as_parts_equals_the_simple_one() {
    let simple =
        json!({ "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50 });
    let parts = json!({ "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
        "parts": { "L": [{ "type": "lane", "w": 12, "slope": 0.02 }, { "type": "shoulder", "w": 4, "slope": 0.04 }],
                   "R": [{ "type": "lane", "w": 12, "slope": 0.02 }, { "type": "shoulder", "w": 4, "slope": 0.04 }] } });
    let mut a = project(simple, 103.0);
    let mut b = project(parts, 103.0);
    let ia = item(&mut a);
    let ib = item(&mut b);
    let sa = ia["sections"].as_array().expect("sections a");
    let sb = ib["sections"].as_array().expect("sections b");
    assert_eq!(sa.len(), sb.len(), "the same section count");
    for (x, y) in sa.iter().zip(sb.iter()) {
        for side in ["L", "R"] {
            let pa = x[side].as_array().expect("a side");
            let pb = y[side].as_array().expect("b side");
            assert_eq!(pa.len(), pb.len(), "the same point count on {side} at {}", x["sta"]);
            for (p, q) in pa.iter().zip(pb.iter()) {
                for k in ["x", "y", "z"] {
                    near(q[k].as_f64().unwrap(), p[k].as_f64().unwrap(), 1e-9, &format!("{side}.{k} at {}", x["sta"]));
                }
            }
        }
    }
}

#[test]
fn different_cut_and_fill_on_each_side_and_no_end_on_the_parts_path() {
    // ground at 100, road at 97 → a cut; left 1:1, right 4:1
    let mut p = project(
        json!({ "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
            "parts": { "L": [{ "type": "lane", "w": 12, "slope": 0.02 }, { "type": "daylight", "cut": 1, "fill": 1 }],
                       "R": [{ "type": "lane", "w": 12, "slope": 0.02 }, { "type": "daylight", "cut": 4, "fill": 4 }] } }),
        97.0,
    );
    let info = item(&mut p);
    let s = section(&info, 500.0);
    let reach = |side: &str| -> (f64, f64) {
        let d = s[side].as_array().expect("det");
        let n = d.len();
        let last = &d[n - 1];
        let prev = &d[n - 2];
        let gap =
            (last["x"].as_f64().unwrap() - prev["x"].as_f64().unwrap()).hypot(last["y"].as_f64().unwrap() - prev["y"].as_f64().unwrap());
        (gap, 100.0 - prev["z"].as_f64().unwrap())
    };
    let (dl_l, hl) = reach("L");
    let (dl_r, hr) = reach("R");
    near(dl_l, 1.0 * hl, 1e-4, "left cut slope 1:1");
    near(dl_r, 4.0 * hr, 1e-4, "right cut slope 4:1");
    assert!(dl_r > 3.0 * dl_l, "the right side reaches much further out");

    // parts with no daylight and noEnd L: the left stops flat at the edge; the right casts the assembly's slopes
    let mut q = project(
        json!({ "on": true, "lane": 12, "laneSlope": 0.02, "shoulder": 4, "shoulderSlope": 0.04, "cut": 2, "fill": 3, "step": 50,
            "noEnd": { "L": true },
            "parts": { "L": [{ "type": "lane", "w": 12, "slope": 0.02 }], "R": [{ "type": "lane", "w": 12, "slope": 0.02 }] } }),
        103.0,
    );
    let qi = item(&mut q);
    let qs = section(&qi, 500.0);
    let l = qs["L"].as_array().expect("left det");
    let r = qs["R"].as_array().expect("right det");
    let ldl = l.last().unwrap();
    let leop = &l[l.len() - 2];
    assert_eq!(ldl["kind"], json!("flat"), "left stops at the edge: {ldl}");
    near(off(ldl, leop), 0.01, 1e-9, "eps (ft) out from the last part edge");
    near(ldl["z"].as_f64().unwrap(), leop["z"].as_f64().unwrap(), 1e-12, "at the edge height");
    let rdl = r.last().unwrap();
    assert_ne!(rdl["kind"], json!("flat"), "the right casts to the ground: {rdl}");
    assert!(off(rdl, &r[r.len() - 2]) > 0.1, "the right daylight reaches toward the ground");
}
