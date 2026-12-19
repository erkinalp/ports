//! cc-civil's `terrain-section.js` and `platform.js` against the values in the frozen 0.14.0 tests
//! `tests/bin/test-civilcraft-river.mjs` (§ terrain-section) and `tests/bin/test-civilcraft-platform.mjs`
//! (cut and fill map, depth classes, spot levels, sloped pads, free sections). The first tests build the pad top as a
//! flat TIN; `a_walled_pad_grades_without_an_embankment` uses the project's real walled-pad grading (sides.js in
//! daylightPad, 0.7.1).

use cc_civil::geo::P2;
use cc_civil::platform as pf;
use cc_civil::points::Pt;
use cc_civil::project::Project;
use cc_civil::sides as sd;
use cc_civil::terrain_section as ts;
use cc_civil::tin::{ZPt, build_surface};
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn plane_surface() -> cc_civil::tin::Surface {
    let mut pts = Vec::new();
    for i in 0..=20 {
        for j in 0..=20 {
            let x = i as f64 * 10.0;
            let y = j as f64 * 10.0;
            pts.push(ZPt { x, y, z: Some(100.0 + 0.1 * x) });
        }
    }
    build_surface(&pts, &[], None, 0.0).surface.expect("plane surface")
}
fn pad_surface() -> cc_civil::tin::Surface {
    let pad = vec![P2 { x: 40.0, y: 60.0 }, P2 { x: 70.0, y: 60.0 }, P2 { x: 70.0, y: 80.0 }, P2 { x: 40.0, y: 80.0 }];
    let pts: Vec<ZPt> = pad.iter().map(|p| ZPt { x: p.x, y: p.y, z: Some(105.5) }).collect();
    build_surface(&pts, &[], Some(&pad), 0.0).surface.expect("flat pad surface")
}
fn pad_poly() -> Vec<P2> {
    vec![P2 { x: 40.0, y: 60.0 }, P2 { x: 70.0, y: 60.0 }, P2 { x: 70.0, y: 80.0 }, P2 { x: 40.0, y: 80.0 }]
}
fn line(xy: &[(f64, f64)]) -> Vec<P2> {
    xy.iter().map(|(x, y)| P2 { x: *x, y: *y }).collect()
}

#[test]
fn terrain_section_functions() {
    let l = line(&[(0.0, 0.0), (10.0, 0.0)]);
    near(ts::line_length(&l), 10.0, 1e-12, "line length");
    let p = ts::point_at(&l, 5.0);
    near(p["x"].as_f64().unwrap_or(0.0), 5.0, 1e-12, "pointAt x");
    near(p["y"].as_f64().unwrap_or(0.0), 0.0, 1e-12, "pointAt y");
    near(p["dir"].as_f64().unwrap_or(0.0), 0.0, 1e-12, "pointAt dir");
    let p = ts::point_at(&l, 50.0);
    near(p["x"].as_f64().unwrap_or(0.0), 10.0, 1e-12, "past the end clamps");
    // locateOn: off is negative to the left, positive to the right
    let q = ts::locate_on(&l, P2 { x: 5.0, y: 2.0 }).expect("on");
    near(q["d"].as_f64().unwrap_or(0.0), 5.0, 1e-12, "d");
    near(q["off"].as_f64().unwrap_or(0.0), -2.0, 1e-12, "left is negative");
    let q = ts::locate_on(&l, P2 { x: 5.0, y: -2.0 }).expect("on");
    near(q["off"].as_f64().unwrap_or(0.0), 2.0, 1e-12, "right is positive");
    assert_eq!(q["dir"].as_f64().map(|d| d.abs() < 1e-12), Some(true));
    // crossing
    let a = line(&[(0.0, 0.0), (10.0, 10.0)]);
    let b = line(&[(0.0, 10.0), (10.0, 0.0)]);
    let c = ts::crossing(&a, &b).expect("a crossing");
    near(c["da"].as_f64().unwrap_or(0.0), 50f64.sqrt(), 1e-9, "da");
    near(c["db"].as_f64().unwrap_or(0.0), 50f64.sqrt(), 1e-9, "db");
    near(c["x"].as_f64().unwrap_or(0.0), 5.0, 1e-9, "x");
    near(c["y"].as_f64().unwrap_or(0.0), 5.0, 1e-9, "y");
    assert!(ts::crossing(&l, &line(&[(0.0, 1.0), (10.0, 1.0)])).is_none(), "parallel: none");
    // squareAcross: left to the line's left (+y here), right to its right
    let sq = ts::square_across(&l, 5.0, 1.0, 2.0);
    near(sq[0].x, 5.0, 1e-12, "sq left x");
    near(sq[0].y, 1.0, 1e-12, "sq left y");
    near(sq[1].x, 5.0, 1e-12, "sq right x");
    near(sq[1].y, -2.0, 1e-12, "sq right y");
    // cutSection on the plane surface
    let s = plane_surface();
    let cut = ts::cut_section(&s, &line(&[(0.0, 5.0), (10.0, 5.0)]), 0.0);
    near(cut.length, 10.0, 1e-9, "cut length");
    assert_eq!(cut.runs.len(), 1, "one run");
    assert!(cut.breaks >= 1, "edge crossings counted");
    let first = cut.runs[0].first().copied().expect("a point");
    near(first.o, 0.0, 1e-9, "o at the start");
    near(first.z, 100.0, 1e-9, "z at x = 0");
    let last = cut.runs[0].last().copied().expect("a point");
    near(last.o, 10.0, 1e-9, "o at the end");
    near(last.z, 101.0, 1e-9, "z at x = 10");
    // zAt / lowest / flatten on the plane along x
    let ozs = vec![vec![cc_civil::sections::OZ { o: 0.0, z: 100.0 }, cc_civil::sections::OZ { o: 10.0, z: 101.0 }]];
    near(ts::z_at(&ozs, 5.0).unwrap_or(f64::NAN), 100.5, 1e-12, "zAt");
    assert!(ts::z_at(&ozs, 20.0).is_none(), "outside the run: none");
    let lo = ts::lowest(&ozs).expect("lowest");
    near(lo["o"].as_f64().unwrap_or(0.0), 0.0, 1e-12, "lowest o");
    assert_eq!(ts::flatten(&ozs).len(), 2);
    // origin shifts o
    let shifted = ts::cut_section(&s, &line(&[(0.0, 5.0), (10.0, 5.0)]), 100.0);
    near(shifted.runs[0][0].o, -100.0, 1e-9, "origin shifts o");
}

#[test]
fn depth_map_classes_and_spot_levels() {
    let eg = plane_surface();
    let pad = pad_surface();
    let regs = vec![pad_poly()];
    let m = pf::depth_map(&eg, &pad, 1.0, Some(&regs), None, 4e6);
    near(m["cut"].as_f64().unwrap_or(0.0), 225.0, 14.0, "cut by hand: 225");
    near(m["fill"].as_f64().unwrap_or(0.0), 225.0, 14.0, "fill by hand: 225");
    near(m["maxCut"].as_f64().unwrap_or(0.0), 1.5, 0.12, "deepest cut 1.5");
    near(m["maxFill"].as_f64().unwrap_or(0.0), 1.5, 0.12, "highest fill 1.5");
    assert_eq!(m["cells"].as_array().map(Vec::len), Some(600), "30 x 20 cells");
    let sum: f64 = m["cells"].as_array().cloned().unwrap_or_default().iter().map(|c| c["dz"].as_f64().unwrap_or(0.0)).sum();
    near(sum, m["fill"].as_f64().unwrap_or(0.0) - m["cut"].as_f64().unwrap_or(0.0), 1e-9, "the cells add up to net fill");
    // cell picked when none given; a tiny region gives no cells
    let auto = pf::depth_map(&eg, &pad, 0.0, Some(&regs), None, 4e6);
    assert!(auto["cell"].as_f64().unwrap_or(0.0) > 0.0);
    let none = pf::depth_map(&eg, &pad, 1.0, Some(&[line(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)])]), None, 4e6);
    assert_eq!(none["cells"].as_array().map(Vec::len), Some(0));
    assert_eq!(
        pf::depth_map(&eg, &pad, 1.0, Some(&regs), Some([10.0, 10.0, 10.0, 10.0]), 4e6)["cells"].as_array().map(Vec::len),
        Some(0),
        "no extent: no cells"
    );

    let cl = pf::depth_classes(&m, 0.5);
    assert_eq!((cl.n_cut, cl.n_fill, cl.legend.len(), cl.levels.len()), (3, 3, 7, 7), "steps of 0.5 over 1.5: 3 cut + level + 3 fill");
    assert_eq!([cl.class_of(-1.4), cl.class_of(-0.2), cl.class_of(0.0), cl.class_of(0.2), cl.class_of(1.4)], [0, 2, 3, 4, 6]);
    assert_eq!([cl.class_of(-1.5), cl.class_of(1.5), cl.class_of(-0.5), cl.class_of(0.5000001)], [0, 6, 2, 5]);
    assert_eq!(cl.class_of(-99.0), 0, "clamped at the deepest cut");
    assert_eq!(cl.class_of(99.0), 6, "clamped at the highest fill");
    assert_eq!(cl.levels, vec![-1.5, -1.0, -0.5, 0.0, 0.5, 1.0, 1.5]);
    let auto = pf::depth_classes(&m, 0.0);
    assert!(auto.step > 0.0, "a step is picked when none is given");
    assert_eq!(auto.step, 0.5, "1.5 / 5 = 0.3 -> 0.5");
    let flat = pf::depth_classes(&json!({ "maxCut": 0, "maxFill": 0 }), 0.0);
    assert_eq!(flat.step, 1.0);

    let sp = pf::spot_levels(&eg, &pad, 5.0, Some(&regs), None);
    assert_eq!(sp.len(), 24, "spot levels on a 5-unit grid inside the 30 x 20 pad: 6 x 4");
    assert_eq!(sp.iter().filter(|s| s["extreme"] == json!(true)).count(), 2);
    let lo = sp.iter().find(|s| s["extreme"] == json!(true) && s["dz"].as_f64().unwrap_or(0.0) < 0.0).expect("lowest cut");
    let hi = sp.iter().find(|s| s["extreme"] == json!(true) && s["dz"].as_f64().unwrap_or(0.0) > 0.0).expect("highest fill");
    assert!(
        lo["x"].as_f64().unwrap_or(0.0) > 62.0 && hi["x"].as_f64().unwrap_or(100.0) < 48.0,
        "cut deepest at the high (east) end, fill at the low (west) end"
    );
    near(
        lo["zd"].as_f64().unwrap_or(0.0) - lo["zg"].as_f64().unwrap_or(0.0),
        lo["dz"].as_f64().unwrap_or(0.0),
        1e-9,
        "dz = design - ground",
    );
    assert!(pf::spot_levels(&eg, &pad, 0.0, Some(&regs), None).is_empty());
}

#[test]
fn sloped_pads() {
    let sq = vec![json!({ "x": 0, "y": 0 }), json!({ "x": 10, "y": 0 }), json!({ "x": 10, "y": 10 }), json!({ "x": 0, "y": 10 })];
    let q = pf::plane_pad(&sq, P2 { x: 0.0, y: 0.0 }, 100.0, 0.0, 0.05);
    assert_eq!(q[0]["z"], json!(100.0));
    near(q[1]["z"].as_f64().unwrap_or(0.0), 100.5, 1e-12, "rising 5 % along x");
    near(q[2]["z"].as_f64().unwrap_or(0.0), 100.5, 1e-12, "z");
    assert_eq!(q[3]["z"], json!(100.0));
    let d = pf::plane_pad(&sq, P2 { x: 0.0, y: 0.0 }, 100.0, std::f64::consts::PI / 4.0, 0.1);
    near(d[2]["z"].as_f64().unwrap_or(0.0), 100.0 + 0.1 * 200f64.sqrt(), 1e-12, "rising along the diagonal");
    let r = pf::ramp_pad(P2 { x: 0.0, y: 0.0 }, P2 { x: 20.0, y: 0.0 }, 100.0, 101.0, 3.0);
    assert_eq!(r["ok"], json!(true));
    assert_eq!(r["pts"].as_array().map(Vec::len), Some(4));
    near(r["grade"].as_f64().unwrap_or(0.0), 0.05, 1e-12, "grade");
    near(r["length"].as_f64().unwrap_or(0.0), 20.0, 1e-12, "length");
    near(r["pts"][0]["y"].as_f64().unwrap_or(0.0), 1.5, 1e-12, "y corner");
    near(r["pts"][3]["y"].as_f64().unwrap_or(0.0), -1.5, 1e-12, "y corner");
    assert_eq!(r["pts"][0]["z"], json!(100.0));
    assert_eq!(r["pts"][1]["z"], json!(101.0));
    assert_eq!(pf::ramp_pad(P2 { x: 0.0, y: 0.0 }, P2 { x: 0.0, y: 0.0 }, 0.0, 1.0, 3.0)["ok"], json!(false));
    assert_eq!(pf::ramp_pad(P2 { x: 0.0, y: 0.0 }, P2 { x: 1.0, y: 0.0 }, 0.0, 1.0, 0.0)["ok"], json!(false));
}

#[test]
fn free_sections_csv_svg_and_line_cleaning() {
    let eg = plane_surface();
    let pad = pad_surface();
    let regs = vec![pad_poly()];
    let l = line(&[(0.0, 70.0), (100.0, 70.0)]);
    let s = pf::free_section(&eg, Some(&pad), &l, Some(&regs));
    near(s["length"].as_f64().unwrap_or(0.0), 100.0, 1e-9, "length");
    near(s["cut"].as_f64().unwrap_or(0.0), 11.25, 0.8, "cut area by hand 11.25");
    near(s["fill"].as_f64().unwrap_or(0.0), 11.25, 0.8, "fill area by hand 11.25");
    let parts = s["parts"].as_array().cloned().unwrap_or_default();
    assert!(parts.iter().any(|p| p["kind"] == json!("fill")) && parts.iter().any(|p| p["kind"] == json!("cut")));
    let f = parts.iter().find(|p| p["kind"] == json!("fill")).expect("fill");
    let c = parts.iter().find(|p| p["kind"] == json!("cut")).expect("cut");
    assert!(f["o1"].as_f64().unwrap_or(0.0) <= 56.0 && c["o0"].as_f64().unwrap_or(0.0) >= 54.0, "fill west of x=55, cut east");
    let ground = s["ground"].as_array().cloned().unwrap_or_default();
    assert_eq!(ground.len(), 1, "the ground runs as one");
    let g0 = ground[0].as_array().cloned().unwrap_or_default();
    near(g0[0]["o"].as_f64().unwrap_or(0.0), 0.0, 1e-9, "starts at o = 0");
    near(g0[0]["z"].as_f64().unwrap_or(0.0), 100.0, 1e-9, "z 100 at x = 0");
    near(g0.last().and_then(|p| p["z"].as_f64()).unwrap_or(0.0), 110.0, 1e-9, "z 110 at x = 100");
    let design = s["design"].as_array().cloned().unwrap_or_default();
    assert!(!design.is_empty());
    for r in &design {
        let rr = r.as_array().cloned().unwrap_or_default();
        assert!(
            rr[0]["o"].as_f64().unwrap_or(0.0) > 30.0 && rr.last().and_then(|p| p["o"].as_f64()).unwrap_or(0.0) < 80.0,
            "design only inside the graded region"
        );
    }
    let off = pf::free_section(&eg, Some(&pad), &line(&[(0.0, 150.0), (100.0, 150.0)]), Some(&regs));
    assert_eq!(off["cut"], json!(0.0));
    assert_eq!(off["fill"], json!(0.0));
    assert!(off["design"].as_array().map(Vec::is_empty).unwrap_or(false), "a line that misses the pad has no design");
    let bent = pf::free_section(&eg, Some(&pad), &line(&[(20.0, 70.0), (55.0, 70.0), (55.0, 110.0)]), Some(&regs));
    near(bent["length"].as_f64().unwrap_or(0.0), 75.0, 1e-9, "a bent line: both legs");
    assert_eq!(bent["marks"].as_array().map(Vec::len), Some(3));
    near(bent["marks"][1]["o"].as_f64().unwrap_or(0.0), 35.0, 1e-9, "the corner is marked at 35");
    let none = pf::free_section(&eg, None, &l, None);
    assert!(none["design"].as_array().map(Vec::is_empty).unwrap_or(false) && none["cut"] == json!(0.0));
    // polylineSpans
    let spans = pf::polyline_spans(&l, &regs);
    assert_eq!(spans.len(), 1);
    near(spans[0][0], 40.0, 1e-9, "span start");
    near(spans[0][1], 70.0, 1e-9, "span end");
    // SVG
    let svg = pf::free_section_svg(&s, "ft", 0.0, 900.0, 360.0);
    assert!(
        svg.starts_with("<svg")
            && svg.contains("data-kind=\"cut\"")
            && svg.contains("data-kind=\"fill\"")
            && svg.contains("data-free-section"),
        "SVG: both shaded kinds"
    );
    assert!(
        svg.contains("100 ft") && (svg.contains("11.2") || svg.contains("11.3") || svg.contains("11.1") || svg.contains("11.0")),
        "the SVG title carries the length and areas: {svg:.300}"
    );
    // CSV
    let csv = pf::free_section_csv(&s, "ft");
    let rows: Vec<&str> = csv.split("\r\n").collect();
    assert_eq!(rows[0], "Distance (ft),Ground,Design", "CSV header");
    assert!(rows.iter().any(|l| l.starts_with("Cut area")), "areas rows");
    assert!(rows[1].starts_with("0,100"), "first row: {}", rows[1]);
    assert!(csv.ends_with("\r\n"));
    // cleanSectionLines: bounded, cleaned, ids made
    let junk = json!([
        { "id": "sl9", "name": "A\u{0}B", "line": [{ "x": 0, "y": 0 }, { "x": 10, "y": 0 }] },
        { "name": "one point", "line": [{ "x": 0, "y": 0 }] },
        { "id": "bad", "line": [{ "x": 0, "y": 0 }, { "x": 5, "y": 5 }, { "x": 10, "y": 10 }] },
        { "id": "same", "name": "A\u{0}B", "line": [{ "x": 0, "y": 0 }, { "x": 0, "y": 0 }] }
    ]);
    let mut n = 0;
    let out = pf::clean_section_lines(Some(&junk), || {
        n += 1;
        format!("slx{n}")
    });
    assert_eq!(out.len(), 2, "junk lines are dropped: {out:?}");
    assert_eq!(out[0]["id"], json!("sl9"));
    assert_eq!(out[0]["name"], json!("A B"));
    assert!(!out[0]["name"].as_str().unwrap_or("").chars().any(|c| c.is_control()));
    assert_eq!(out[1]["id"], json!("slx1"), "ids made for lines without one");
    assert_eq!(out[1]["line"].as_array().map(Vec::len), Some(3));
}

#[test]
fn a_walled_pad_grades_without_an_embankment() {
    // the JS platform test's setup: a 5 % slope, a 30 x 20 pad at 105.5 and retaining walls all round 0.05 thick
    let mut p = Project::new();
    p.state["units"] = json!("ft");
    let mut pts = Vec::new();
    let mut n = 1usize;
    let mut x = 0.0;
    while x <= 200.0 {
        let mut y = 0.0;
        while y <= 200.0 {
            pts.push(Pt { n: n.to_string(), x, y, z: Some(100.0 + 0.1 * x), d: "GR".into(), blk: None });
            n += 1;
            y += 10.0;
        }
        x += 10.0;
    }
    p.set_points(pts, "slope.csv");
    let mut sides = sd::set_side(None, &json!("all"), &json!({ "wall": true }), 4, "ft").expect("sides");
    sides["wallT"] = json!(0.05);
    p.change("Pad", &mut |s: &mut Value| {
        s["pads"] = json!([{ "id": "p1", "name": "House", "pts": [{ "x": 40, "y": 60 }, { "x": 70, "y": 60 }, { "x": 70, "y": 80 }, { "x": 40, "y": 80 }],
            "z": 105.5, "cut": 2, "fill": 2, "sides": sides }]);
    });
    let eg = p.eg();
    let eg_s = eg.surface.as_ref().expect("existing ground");
    let g = p.graded();
    let gs = g.surface.as_ref().expect("a graded surface");
    assert_eq!(g.regions.iter().filter(|r| r.is_some()).count(), 1, "one walled pad region");
    assert_eq!(g.items.len(), 1);
    assert_eq!(g.items[0].kind, "pad");
    assert!(g.items[0].problems.is_empty(), "{:?}", g.items[0].problems);
    let rays = g.items[0].info.get("rays").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(rays.iter().any(|r| r["kind"] == json!("wall")), "wall rays are made for the walls");
    assert!(g.items[0].info.get("walls").and_then(Value::as_array).is_some_and(|a| !a.is_empty()), "the walls come out of daylightPad");
    let regions: Vec<Vec<P2>> = g.regions.iter().flatten().map(|poly| poly.iter().map(|q| P2 { x: q.x, y: q.y }).collect()).collect();
    let m = pf::depth_map(eg_s, gs, 1.0, Some(&regions), None, 4e6);
    let cut = m["cut"].as_f64().unwrap_or(0.0);
    let fill = m["fill"].as_f64().unwrap_or(0.0);
    assert!((cut - 225.0).abs() <= 14.0, "cut by hand 225, the wall strip the only difference ({cut})");
    assert!((fill - 225.0).abs() <= 14.0, "fill by hand 225 ({fill})");
    let max_cut = m["maxCut"].as_f64().unwrap_or(0.0);
    let max_fill = m["maxFill"].as_f64().unwrap_or(0.0);
    assert!((max_cut - 1.5).abs() <= 0.12, "deepest cut 1.5 ({max_cut})");
    assert!((max_fill - 1.5).abs() <= 0.12, "highest fill 1.5 ({max_fill})");
    // the pad's sides survive the project file
    let j = p.to_json();
    let (q, _) = Project::from_json(&j).expect("reopen");
    let saved = q.state.get("pads").and_then(|v| v.get(0)).and_then(|v| v.get("sides")).cloned().unwrap_or(Value::Null);
    assert_eq!(saved["wallT"], json!(0.05), "the wall thickness is kept in the file");
    let (mut q2, _) = Project::from_json(&j).expect("reopen");
    assert!(
        q2.graded().items.first().and_then(|i| i.info.get("walls")).and_then(Value::as_array).is_some_and(|a| !a.is_empty()),
        "a reopened walled pad still has its side settings and grades its walls"
    );
}
