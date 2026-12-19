//! cc-civil's `surface-volume.js` against the frozen 0.14.0 test `tests/bin/test-civilcraft-volume-1209.mjs`
//! (MW.284): the exact triangle-prism method and the grid method, outlines, shrink and swell, depth bands, the CSV,
//! and the project's volume surfaces kept in the file and worked out again whenever a surface changes.

use cc_civil::geo::P3;
use cc_civil::grading;
use cc_civil::points::Pt;
use cc_civil::project::Project;
use cc_civil::surface_volume as sv;
use cc_civil::tin::{self, Surface};
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!(a.is_finite() && b.is_finite() && (a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn surf(pts: &[(f64, f64, f64)], faces: &[[f64; 3]]) -> Surface {
    let ps: Vec<Option<P3>> = pts.iter().map(|(x, y, z)| Some(P3 { x: *x, y: *y, z: *z })).collect();
    let fs: Vec<Vec<f64>> = faces.iter().map(|f| f.to_vec()).collect();
    tin::surface_from_faces(&ps, &fs).surface.expect("a surface")
}
fn square(f: impl Fn(f64, f64) -> f64, ox: f64, oy: f64, diag: bool) -> Surface {
    let c = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    let pts: Vec<(f64, f64, f64)> = c.iter().map(|(x, y)| (x + ox, y + oy, f(*x, *y))).collect();
    let faces = if diag { [[0.0, 1.0, 3.0], [1.0, 2.0, 3.0]] } else { [[0.0, 1.0, 2.0], [0.0, 2.0, 3.0]] };
    surf(&pts, &faces)
}
fn flat(z: f64, ox: f64, oy: f64) -> Surface {
    square(|_, _| z, ox, oy, false)
}
fn pyramid(apex: f64, base: f64, ox: f64, oy: f64) -> Surface {
    surf(
        &[(ox, oy, base), (ox + 10.0, oy, base), (ox + 10.0, oy + 10.0, base), (ox, oy + 10.0, base), (ox + 5.0, oy + 5.0, apex)],
        &[[0.0, 1.0, 4.0], [1.0, 2.0, 4.0], [2.0, 3.0, 4.0], [3.0, 0.0, 4.0]],
    )
}
fn cmp(base: &Surface, comp: &Surface, o: &sv::CompareOpts) -> Value {
    sv::compare_surfaces(Some(base), Some(comp), o)
}
fn opts(method: &str) -> sv::CompareOpts {
    sv::CompareOpts { method: method.to_string(), ..sv::CompareOpts::default() }
}

#[test]
fn two_planes() {
    let base = flat(0.0, 0.0, 0.0);
    let comp = square(|x, _| 0.1 * x - 0.5, 0.0, 0.0, false);
    let r = cmp(&base, &comp, &sv::CompareOpts::default());
    assert_eq!(r["ok"], json!(true));
    assert_eq!(r["method"], json!("prism"), "worked out by triangle prisms");
    near(num(&r, "fill"), 12.5, 1e-9, "fill 12.5");
    near(num(&r, "cut"), 12.5, 1e-9, "cut 12.5");
    near(num(&r, "net"), 0.0, 1e-9, "net 0");
    near(num(&r, "fillArea"), 50.0, 1e-9, "fill area 50");
    near(num(&r, "cutArea"), 50.0, 1e-9, "cut area 50");
    near(num(&r, "area"), 100.0, 1e-9, "area 100");
    near(num(&r, "maxCut"), 0.5, 1e-9, "largest depth of cut 0.5");
    near(num(&r, "maxFill"), 0.5, 1e-9, "largest height of fill 0.5");
    let zero = r["zero"].as_array().cloned().unwrap_or_default();
    assert!(!zero.is_empty(), "the line of no cut and no fill is there");
    for z in &zero {
        let a = z.get(0).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let b = z.get(2).and_then(Value::as_f64).unwrap_or(f64::NAN);
        near(a, 5.0, 1e-9, "zero line at x = 5");
        near(b, 5.0, 1e-9, "zero line at x = 5");
    }
    let base2 = square(|_, _| 0.0, 0.0, 0.0, true);
    let r2 = cmp(&base2, &comp, &sv::CompareOpts::default());
    near(num(&r2, "fill"), 12.5, 1e-9, "the other diagonal gives the same fill");
    near(num(&r2, "cut"), 12.5, 1e-9, "the other diagonal gives the same cut");
    let pieces = r["pieces"].as_array().cloned().unwrap_or_default();
    assert!(!pieces.is_empty(), "pieces are kept");
    for p in &pieces {
        for d in p["d"].as_array().cloned().unwrap_or_default() {
            assert!(d.as_f64().unwrap_or(1e9).abs() <= 0.5 + 1e-12, "a piece's depth is within 0.5: {d}");
        }
    }
}

#[test]
fn pyramid_volume() {
    let base = flat(0.0, 0.0, 0.0);
    let r = cmp(&base, &pyramid(3.0, 0.0, 0.0, 0.0), &sv::CompareOpts::default());
    near(num(&r, "fill"), 100.0, 1e-9, "a pyramid over a flat base is 100 fill");
    near(num(&r, "cut"), 0.0, 1e-9, "and no cut");
    near(num(&r, "maxFill"), 3.0, 1e-9, "its highest point is 3");
    let p2 = pyramid(3.0, -1.0, 0.0, 0.0);
    let r2 = cmp(&base, &p2, &sv::CompareOpts::default());
    near(num(&r2, "fill"), 56.25, 1e-9, "with the base lowered by 1: fill 56.25");
    near(num(&r2, "cut"), 56.25 - 100.0 / 3.0, 1e-9, "cut 22.9167");
    near(num(&r2, "net"), 100.0 / 3.0, 1e-9, "net is 33.33");
    let r3 = cmp(&p2, &base, &sv::CompareOpts::default());
    near(num(&r3, "cut"), num(&r2, "fill"), 1e-9, "swapping swaps cut and fill");
    near(num(&r3, "fill"), num(&r2, "cut"), 1e-9, "swapping swaps cut and fill");
}

#[test]
fn outlines() {
    let base = flat(0.0, 0.0, 0.0);
    let comp = square(|x, _| 0.1 * x - 0.5, 0.0, 0.0, false);
    let rect = [(2.0, 0.0), (8.0, 0.0), (8.0, 10.0), (2.0, 10.0)];
    let poly = |p: &[(f64, f64)]| vec![p.iter().map(|(x, y)| cc_civil::geo::P2 { x: *x, y: *y }).collect::<Vec<_>>()];
    let mut o = sv::CompareOpts { region: Some(poly(&rect)), ..sv::CompareOpts::default() };
    let r = cmp(&base, &comp, &o);
    near(num(&r, "fill"), 4.5, 1e-9, "inside a rectangle: fill 4.5");
    near(num(&r, "cut"), 4.5, 1e-9, "inside a rectangle: cut 4.5");
    let rev: Vec<(f64, f64)> = rect.iter().rev().copied().collect();
    o.region = Some(poly(&rev));
    near(num(&cmp(&base, &comp, &o), "fill"), 4.5, 1e-9, "an outline drawn clockwise gives the same");
    let up = square(|_, _| 1.0, 0.0, 0.0, false);
    let l = [(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (4.0, 4.0), (4.0, 10.0), (0.0, 10.0)];
    let rl = cmp(&base, &up, &sv::CompareOpts { region: Some(poly(&l)), ..sv::CompareOpts::default() });
    near(num(&rl, "fill"), 64.0, 1e-9, "an L-shaped outline: fill 64");
    near(num(&rl, "fillArea"), 64.0, 1e-9, "an L-shaped outline: area 64");
    near(num(&rl, "cut"), 0.0, 1e-9, "an L-shaped outline: no cut");
    let bow = [(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)];
    assert_eq!(cmp(&base, &up, &sv::CompareOpts { region: Some(poly(&bow)), ..sv::CompareOpts::default() })["why"], json!("outline"));
    let off = [(50.0, 50.0), (60.0, 50.0), (60.0, 60.0)];
    assert_eq!(cmp(&base, &up, &sv::CompareOpts { region: Some(poly(&off)), ..sv::CompareOpts::default() })["why"], json!("empty"));
    let far = square(|_, _| 1.0, 20.0, 0.0, false);
    assert_eq!(cmp(&base, &far, &sv::CompareOpts::default())["why"], json!("empty"), "surfaces that do not overlap say so");
    let half = square(|_, _| 1.0, 5.0, 0.0, false);
    let rh = cmp(&base, &half, &sv::CompareOpts::default());
    near(num(&rh, "fill"), 50.0, 1e-9, "only the overlap is counted: fill 50");
    near(num(&rh, "area"), 50.0, 1e-9, "only the overlap is counted: area 50");
}

#[test]
fn grid_cells() {
    let base = flat(0.0, 0.0, 0.0);
    let comp = square(|x, _| 0.1 * x - 0.5, 0.0, 0.0, false);
    let g = cmp(&base, &comp, &sv::CompareOpts { method: "grid".into(), cell: 0.1, ..sv::CompareOpts::default() });
    assert_eq!(g["method"], json!("grid"));
    near(num(&g, "cell"), 0.1, 1e-12, "a typed cell size is used");
    near(num(&g, "cells"), 10000.0, 1e-12, "and says how many cells");
    near(num(&g, "cut"), 12.5, 0.02, "close to the exact cut");
    near(num(&g, "fill"), 12.5, 0.02, "close to the exact fill");
    let gp = cmp(
        &flat(0.0, 0.0, 0.0),
        &pyramid(3.0, 0.0, 0.0, 0.0),
        &sv::CompareOpts { method: "grid".into(), cell: 0.05, ..sv::CompareOpts::default() },
    );
    near(num(&gp, "fill"), 100.0, 1.0, "a pyramid by grid is within 1 of 100");
    let auto = cmp(&base, &comp, &opts("grid"));
    assert!(num(&auto, "cell") > 0.0 && num(&auto, "cells") > 1000.0, "with no cell size one is chosen");
    let gv = grading::grid_volume(&base, &comp, 0.1, None, None, 4e6);
    near(num(&g, "cut"), gv.cut, 1e-9, "the same cut as the Earthwork grid");
    near(num(&g, "fill"), gv.fill, 1e-9, "the same fill as the Earthwork grid");
    assert_eq!(num(&g, "cells"), gv.cells, "the same cell count");
    let huge = cmp(&base, &comp, &sv::CompareOpts { method: "grid".into(), cell: 0.0001, keep: false, ..sv::CompareOpts::default() });
    assert_eq!(huge["raised"], json!(true), "a cell size needing too many cells is raised and says so");
    assert!(num(&huge, "cell") > 0.0001);
}

#[test]
fn shrink_and_swell() {
    let base = flat(0.0, 0.0, 0.0);
    let p = pyramid(3.0, -1.0, 0.0, 0.0);
    let r = cmp(&base, &p, &sv::CompareOpts { shrink: 10.0, swell: 25.0, ..sv::CompareOpts::default() });
    near(num(&r, "cut"), 56.25 - 100.0 / 3.0, 1e-9, "cut in place does not change");
    near(num(&r, "fill"), 56.25, 1e-9, "fill in place does not change");
    near(num(&r, "usable"), 0.9 * num(&r, "cut"), 1e-9, "usable after shrink 10%");
    near(num(&r, "loose"), 1.25 * num(&r, "cut"), 1e-9, "loose after swell 25%");
    near(num(&r, "netAfterShrink"), num(&r, "usable") - num(&r, "fill"), 1e-9, "net after shrink");
    let z = cmp(&base, &p, &sv::CompareOpts::default());
    near(num(&z, "shrink"), 0.0, 1e-12, "no shrink");
    near(num(&z, "swell"), 0.0, 1e-12, "no swell");
    near(num(&z, "usable"), num(&z, "cut"), 1e-9, "usable is the cut");
    near(num(&z, "loose"), num(&z, "cut"), 1e-9, "loose is the cut");
    let bad = cmp(&base, &p, &sv::CompareOpts { shrink: -5.0, swell: f64::NAN, ..sv::CompareOpts::default() });
    near(num(&bad, "shrink"), 0.0, 1e-12, "junk shrink is none");
    near(num(&bad, "swell"), 0.0, 1e-12, "junk swell is none");
}

#[test]
fn far_from_the_origin() {
    let (ox, oy) = (5_000_000.0, 4_000_000.0);
    let base = square(|_, _| 0.0, ox, oy, false);
    let comp = square(|x, _| 0.1 * x - 0.5, ox, oy, false);
    let r = cmp(&base, &comp, &sv::CompareOpts::default());
    near(num(&r, "fill"), 12.5, 1e-6, "a state-plane position gives the same fill");
    near(num(&r, "cut"), 12.5, 1e-6, "a state-plane position gives the same cut");
    let p = cmp(&flat(0.0, ox, oy), &pyramid(3.0, -1.0, ox, oy), &sv::CompareOpts::default());
    near(num(&p, "fill"), 56.25, 1e-6, "and the pyramid's fill");
    near(num(&p, "cut"), 56.25 - 100.0 / 3.0, 1e-6, "and the pyramid's cut");
    let gz = cmp(&flat(0.0, ox, oy), &comp, &sv::CompareOpts { method: "grid".into(), cell: 0.1, ..sv::CompareOpts::default() });
    near(num(&gz, "cut"), 12.5, 0.02, "and by grid");
}

#[test]
fn triangles_of_different_shapes() {
    let f = |x: f64, y: f64| 0.03 * x - 0.02 * y + 1.0;
    let h = |x: f64, y: f64| 0.01 * x + 0.04 * y + 0.5;
    let p = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (3.0, 4.0), (7.0, 6.0), (5.0, 5.0), (2.0, 8.0), (8.0, 2.0)];
    let pts: Vec<(f64, f64, f64)> = p.iter().map(|(x, y)| (*x, *y, f(*x, *y))).collect();
    let a = surf(
        &pts,
        &[
            [0.0, 1.0, 8.0],
            [1.0, 2.0, 5.0],
            [2.0, 3.0, 7.0],
            [3.0, 0.0, 4.0],
            [0.0, 8.0, 4.0],
            [8.0, 1.0, 5.0],
            [4.0, 8.0, 6.0],
            [8.0, 5.0, 6.0],
            [5.0, 2.0, 7.0],
            [5.0, 7.0, 6.0],
            [7.0, 3.0, 4.0],
            [4.0, 6.0, 7.0],
        ],
    );
    let b = square(h, 0.0, 0.0, true);
    let r = cmp(&a, &b, &sv::CompareOpts::default());
    let refr = sv::compare_surfaces(
        Some(&a),
        Some(&b),
        &sv::CompareOpts { method: "grid".into(), cell: 0.02, keep: false, ..sv::CompareOpts::default() },
    );
    near(num(&r, "fill"), num(&refr, "fill"), 0.05, "an irregular base against a square agrees with a fine grid (fill)");
    near(num(&r, "cut"), num(&refr, "cut"), 0.05, "an irregular base against a square agrees with a fine grid (cut)");
    let mean = (h(0.0, 0.0) + h(10.0, 0.0) + h(10.0, 10.0) + h(0.0, 10.0)) / 4.0
        - (f(0.0, 0.0) + f(10.0, 0.0) + f(10.0, 10.0) + f(0.0, 10.0)) / 4.0;
    near(num(&r, "net"), mean * 100.0, 1e-9, "net equals the mean difference of the planes × the area");
}

#[test]
fn depth_bands() {
    let b = sv::bands(3.0, 3.0);
    near(num(&b, "step"), 1.0, 1e-12, "a tidy step reaches the largest depth");
    let edges: Vec<String> = b["edges"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|v| cc_civil::js::num_to_string(v.as_f64().unwrap_or(f64::NAN)))
        .collect();
    assert_eq!(edges.join(","), "-3,-2,-1,0,1,2,3");
    near(sv::band_of(&b, -0.2), -1.0, 0.0, "a depth finds its band");
    near(sv::band_of(&b, 0.2), 0.0, 0.0, "a depth finds its band");
    near(sv::band_of(&b, 2.9), 2.0, 0.0, "a depth finds its band");
    near(sv::band_of(&b, 99.0), 2.0, 0.0, "a depth finds its band");
    near(sv::band_of(&b, -99.0), -3.0, 0.0, "a depth finds its band");
    let c = sv::bands(0.0, 0.4);
    near(num(&c, "step"), 0.1, 1e-12, "only fill: step 0.1");
    near(num(&c, "nc"), 1.0, 0.0, "one cut band is kept for the legend");
    near(num(&c, "nf"), 4.0, 0.0, "four fill bands");
}

#[test]
fn the_table_as_csv() {
    let base = flat(0.0, 0.0, 0.0);
    let p = pyramid(3.0, -1.0, 0.0, 0.0);
    let r = cmp(&base, &p, &sv::CompareOpts { shrink: 10.0, swell: 25.0, ..sv::CompareOpts::default() });
    let info = json!({
        "title": "Test, \"quoted\"", "base": "Existing ground", "comp": "Survey = 2", "outline": "None", "method": "Triangle prisms",
        "unitLen": "ft", "unitVol": "cu ft", "unitArea": "sq ft", "date": "2026-12-09"
    });
    let csv = sv::volume_csv(&r, &info);
    let rows = sv::parse_csv(&csv);
    let get = |k: &str| rows.iter().find(|x| x.first().map(String::as_str) == Some(k)).cloned();
    assert_eq!(rows.first().map(|x| x.join("|")).unwrap_or_default(), "Item|Value|Unit", "a header row");
    assert_eq!(
        get("Title").map(|x| x.get(1).cloned().unwrap_or_default()).unwrap_or_default(),
        "Test, \"quoted\"",
        "a comma and quotes in a name survive"
    );
    let n = |k: &str| get(k).and_then(|x| x.get(1).and_then(|s| s.parse::<f64>().ok())).unwrap_or(f64::NAN);
    near(n("Cut"), num(&r, "cut"), 5e-5, "cut reads back to 4 decimals");
    near(n("Fill"), num(&r, "fill"), 5e-5, "fill reads back to 4 decimals");
    near(n("Net (fill minus cut)"), num(&r, "net"), 5e-5, "net reads back to 4 decimals");
    assert_eq!(get("Cut").and_then(|x| x.get(2).cloned()).unwrap_or_default(), "cu ft", "volume unit in its own column");
    assert_eq!(get("Cut area").and_then(|x| x.get(2).cloned()).unwrap_or_default(), "sq ft", "area unit in its own column");
    assert_eq!(get("Largest depth of cut").and_then(|x| x.get(2).cloned()).unwrap_or_default(), "ft", "length unit in its own column");
    near(n("Shrink"), 10.0, 5e-5, "shrink is in the table");
    near(n("Loose cut after swell"), num(&r, "loose"), 5e-5, "loose cut is in the table");
    assert!(rows.iter().all(|x| x.len() == 3), "every row has three cells");
    let fi = json!({ "title": "=1+1", "base": "a", "comp": "b", "outline": "", "method": "m", "unitLen": "ft", "unitVol": "v", "unitArea": "a" });
    let csv2 = sv::volume_csv(&r, &fi);
    let rows2 = sv::parse_csv(&csv2);
    assert_eq!(
        rows2.iter().find(|x| x.first().map(String::as_str) == Some("Title")).and_then(|x| x.get(1).cloned()).unwrap_or_default(),
        "=1+1",
        "a name that looks like a formula is read back as it was"
    );
    assert!(csv2.contains("\"=1+1\""), "and is quoted in the file");
}

fn plane(x: f64, y: f64) -> f64 {
    100.0 + 0.02 * x + 0.01 * y
}
fn world() -> Project {
    let mut p = Project::new();
    let mut pts = Vec::new();
    let mut n = 1;
    for j in 0..9 {
        for i in 0..9 {
            let x = f64::from(i) * 10.0;
            let y = f64::from(j) * 10.0;
            pts.push(Pt { n: n.to_string(), x, y, z: Some(plane(x, y)), d: "GND".into(), blk: None });
            n += 1;
        }
    }
    p.set_points(pts, "grid");
    p
}
fn extra_survey(p: &mut Project, name: &str, dz: f64) -> String {
    let s = p.eg().surface.clone().expect("eg surface");
    let (pts, faces) = s.to_faces();
    let item = json!({
        "name": name,
        "pts": Value::Array(pts.iter().map(|q| json!({ "x": q.x, "y": q.y, "z": q.z + dz })).collect()),
        "faces": Value::Array(faces.iter().map(|f| json!([f[0], f[1], f[2]])).collect()),
    });
    let ids = p.add_extra_surfaces("Add survey", &[item]);
    ids.first().cloned().unwrap_or_default()
}
fn reopen(p: &Project) -> Project {
    let j = p.to_json();
    Project::from_json(&j).expect("the project opens").0
}
fn choice_keys(p: &mut Project) -> String {
    p.vol_choices().iter().map(|c| c.get("key").and_then(Value::as_str).unwrap_or("").to_string()).collect::<Vec<_>>().join(",")
}

#[test]
fn in_a_project() {
    let mut p = world();
    assert!(p.to_json().get("volSurfaces").is_none(), "a project with none writes no volSurfaces key");
    assert_eq!(choice_keys(&mut p), "eg", "only the existing ground to start with");
    let id1 = extra_survey(&mut p, "Survey 2", -0.5);
    assert_eq!(choice_keys(&mut p), format!("eg,{id1}"), "an extra surface is a choice");
    let r = p.vol_compare(&json!({ "base": "eg", "comp": id1, "method": "prism" }), true);
    assert_eq!(r["ok"], json!(true));
    near(num(&r, "cut"), 0.5 * 80.0 * 80.0, 1e-6, "a survey 0.5 lower over 80 x 80: cut 3200");
    near(num(&r, "fill"), 0.0, 1e-6, "and no fill");
    let steps = p.undo_stack.len();
    let id = p
        .add_vol_surface(
            "Keep volume surface",
            &json!({ "name": "EG to Survey 2", "base": "eg", "comp": id1, "method": "prism", "shrink": 5 }),
        )
        .expect("kept with an id");
    assert!(id.starts_with("vs"), "the id is vs<n>: {id}");
    assert_eq!(p.vol_surfaces().len(), 1, "kept");
    assert_eq!(p.undo_stack.len(), steps + 1, "ONE undo step");
    near(num(&p.vol_result(&id).expect("result"), "usable"), 0.95 * 3200.0, 1e-6, "its result carries the shrink");
    let q = reopen(&p);
    let vs = q.vol_surfaces();
    assert_eq!(vs.len(), 1, "kept through Save and reopen");
    assert_eq!(vs[0]["shrink"], json!(5), "shrink kept");
    assert_eq!(vs[0]["name"], json!("EG to Survey 2"), "name kept");
    near(num(&reopen(&p).vol_result(&id).expect("result"), "cut"), 3200.0, 1e-6, "and worked out again on the reopened project");
    let keys: Vec<String> = p.to_json()["volSurfaces"][0].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let mut sorted = keys.clone();
    sorted.sort();
    let mut want = vec!["base", "comp", "id", "method", "name", "shrink", "show"];
    want.sort_unstable();
    assert_eq!(sorted, want, "only the definition is written, never triangles: {keys:?}");
    let id2 = extra_survey(&mut p, "Lower", -1.0);
    assert!(p.set_vol_surface("Compare", &id, &json!({ "comp": id2 })), "the comparison changes");
    near(num(&p.vol_result(&id).expect("result"), "cut"), 6400.0, 1e-6, "compared with another surface: cut 6400");
    p.undo();
    near(num(&p.vol_result(&id).expect("result"), "cut"), 3200.0, 1e-6, "undo puts the old comparison back");
    let cnt = p.vol_surfaces().len();
    p.set_vol_surface("Hide", &id, &json!({ "show": false }));
    assert_eq!(p.vol_surfaces()[0]["show"], json!(false), "hidden");
    assert_eq!(reopen(&p).vol_surfaces()[0]["show"], json!(false), "hidden stays hidden through Save and reopen");
    p.remove_vol_surface("Remove", &id);
    assert!(cnt == 1 && p.vol_surfaces().is_empty() && p.to_json().get("volSurfaces").is_none(), "removed, and the key is gone");
    p.undo();
    assert_eq!(p.vol_surfaces().len(), 1, "a removal is one undo step");
    let base0 = num(&p.vol_result(&id).expect("result"), "cut");
    let pts: Vec<Pt> = p.points.iter().map(|q| Pt { z: q.z.map(|z| z + 1.0), ..q.clone() }).collect();
    p.set_points(pts, "grid");
    near(
        num(&p.vol_result(&id).expect("result"), "cut"),
        base0 + 80.0 * 80.0,
        1e-6,
        "when the base ground changes the volume surface is worked out again",
    );
    p.remove_extra_surface(&id1);
    assert_eq!(
        p.vol_result(&id).map(|x| x["why"].clone()).unwrap_or(Value::Null),
        json!("nosurface"),
        "a comparison with a surface that was removed says so"
    );
    assert_eq!(p.vol_surfaces().len(), 1, "the definition stays");
}

#[test]
fn in_a_project_outlines_and_junk() {
    let mut p = world();
    p.change("Parcel", &mut |s: &mut Value| {
        if !s.get("parcels").is_some_and(Value::is_array)
            && let Some(o) = s.as_object_mut()
        {
            o.insert("parcels".into(), Value::Array(Vec::new()));
        }
        if let Some(a) = s.get_mut("parcels").and_then(Value::as_array_mut) {
            a.push(json!({ "id": "pc7", "name": "Lot 7", "pts": [{ "x": 10, "y": 10 }, { "x": 40, "y": 10 }, { "x": 40, "y": 40 }, { "x": 10, "y": 40 }] }));
        }
    });
    let id1 = extra_survey(&mut p, "S", 2.0);
    let o = p.vol_outlines();
    assert!(
        o.iter().any(|x| x["key"] == json!("pcpc7") && x["name"] == json!("Lot 7")),
        "a parcel is an outline: {:?}",
        o.iter().map(|x| x["key"].clone()).collect::<Vec<_>>()
    );
    let r = p.vol_compare(&json!({ "base": "eg", "comp": id1, "method": "prism", "outline": "pcpc7" }), true);
    near(num(&r, "fill"), 2.0 * 900.0, 1e-6, "inside the parcel: fill 1800");
    near(num(&r, "fillArea"), 900.0, 1e-6, "inside the parcel: area 900");
    let gone = p.vol_compare(&json!({ "base": "eg", "comp": id1, "method": "prism", "outline": "pcgone" }), true);
    assert_eq!(gone["why"], json!("nooutline"), "an outline that is gone says so");
    p.change("Pad", &mut |s: &mut Value| {
        if let Some(a) = s.get_mut("pads").and_then(Value::as_array_mut) {
            a.push(json!({ "id": "p1", "name": "Pad A", "pts": [{ "x": 20, "y": 20 }, { "x": 40, "y": 20 }, { "x": 40, "y": 40 }, { "x": 20, "y": 40 }], "z": 100.9, "cut": 2, "fill": 3 }));
        }
    });
    assert!(choice_keys(&mut p).split(',').any(|k| k == "fg"), "the proposed ground is a choice once something grades");
    let e = p.vol_compare(&json!({ "base": "eg", "comp": "fg", "method": "prism" }), true);
    let v = p.volumes(0.2).expect("grades");
    let (ec, ef) = (num(&e, "cut"), num(&e, "fill"));
    let (vc, vf) = (num(&v, "cut"), num(&v, "fill"));
    assert!(e["ok"] == json!(true) && ec > 0.0 && ef > 0.0, "cut and fill between the existing and the proposed ground: {e}");
    assert!((ec - vc).abs() / vc < 0.02 && (ef - vf).abs() / vf < 0.02, "within 2% of the Earthwork block: {ec} vs {vc}, {ef} vs {vf}");
    let mut j = p.to_json();
    if let Some(o) = j.as_object_mut() {
        o.insert(
            "volSurfaces".into(),
            json!([
                { "id": "vs1", "name": "ok\u{0000}x", "base": "eg", "comp": "fg", "method": "grid", "cell": -3, "shrink": 1e9, "outline": "<script>" },
                { "id": "zz", "base": "eg", "comp": "fg" },
                { "id": "vs2", "base": "eg", "comp": "eg" },
                { "id": "vs3", "base": "eg", "comp": "sf1", "swell": 20, "show": false, "spots": true },
                null,
                5,
                { "id": "vs1", "base": "eg", "comp": "fg" }
            ]),
        );
    }
    let q = Project::from_json(&j).expect("the junk file opens").0;
    let vs = q.vol_surfaces();
    assert_eq!(vs.len(), 2, "junk and repeats are left out: {vs:?}");
    assert_eq!(vs[0]["id"], json!("vs1"));
    assert_eq!(vs[1]["id"], json!("vs3"));
    assert_eq!(vs[0]["method"], json!("grid"), "the good method is kept");
    assert!(
        vs[0].get("cell").is_none() && vs[0].get("shrink").is_none() && vs[0].get("outline").is_none(),
        "bad numbers and a bad outline are cleaned: {:?}",
        vs[0]
    );
    assert!(!vs[0]["name"].as_str().unwrap_or("").contains('\0'), "control characters are cleaned");
    assert_eq!(vs[1]["swell"], json!(20), "a good swell is kept");
    assert_eq!(vs[1]["show"], json!(false), "hidden kept");
    assert_eq!(vs[1]["spots"], json!(true), "spots kept");
    let mut old = world().to_json();
    if let Some(o) = old.as_object_mut() {
        o.remove("volSurfaces");
    }
    assert_eq!(Project::from_json(&old).expect("the old file opens").0.vol_surfaces().len(), 0, "an old file opens with none");
}
