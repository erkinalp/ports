//! test-civilcraft-route.mjs: the best route across the terrain (route.js). The known answers: the straight line on flat
//! ground, the pass through a ridge, the curve limit, the gap in a forbidden wall, the bog gone round or crossed by its
//! cost, and the earthwork w²·s/4 of a road across a cross-slope.

use cc_civil::route::{Pt3, RouteOpts, directions, find_route, route_curves, route_profile, route_stats};
use serde_json::{Value, json};

fn ok(c: bool, m: &str) {
    assert!(c, "{m}");
}
fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
}
fn flat(x: f64, y: f64) -> Option<f64> {
    if (-50.0..=400.0).contains(&x) && (-150.0..=200.0).contains(&y) { Some(10.0) } else { None }
}
fn ridge(x: f64, y: f64) -> Option<f64> {
    if !(-50.0..=300.0).contains(&x) || !(-150.0..=200.0).contains(&y) {
        return None;
    }
    let hg = (y.abs() * 1.5).min(30.0);
    Some(hg * (1.0 - ((x - 100.0).abs() / 30.0)).max(0.0))
}
fn poly(v: &Value) -> cc_civil::gis_poly::Multi {
    let mut ring: Vec<Vec<f64>> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            if let Some(a) = p.as_array() {
                a.iter().map(|x| x.as_f64().unwrap()).collect()
            } else {
                vec![p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap()]
            }
        })
        .collect();
    if ring.first() != ring.last() {
        let first = ring[0].clone();
        ring.push(first);
    }
    vec![vec![ring]]
}
fn path_of(r: &Value) -> Vec<Pt3> {
    cc_civil::route::read_path(r.get("path"))
}
fn f(r: &Value, k: &str) -> f64 {
    r.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

#[test]
fn directions_are_the_primitive_headings() {
    assert_eq!(directions(1).len(), 8);
    assert_eq!(directions(2).len(), 16);
    assert_eq!(directions(3).len(), 32);
    let d = directions(1);
    assert!(d.windows(2).all(|w| w[0].a <= w[1].a), "sorted by angle");
}

#[test]
fn flat_ground_takes_the_straight_line() {
    let r = find_route(&flat, (0.0, 0.0), (300.0, 100.0), &RouteOpts { cell: Some(5.0), ..Default::default() });
    ok(r["found"] == json!(true), "found on flat ground");
    near(f(&r, "length") / 300.0_f64.hypot(100.0), 1.0, 0.03, "straight within the grid error");
    assert!(f(&r, "maxGrade").abs() < 1e-12, "flat has no grade");
}

#[test]
fn a_ridge_is_crossed_at_the_pass() {
    let opts = RouteOpts { cell: Some(4.0), max_grade: 0.15, bounds: Some([-40.0, -100.0, 290.0, 150.0]), ..Default::default() };
    let r = find_route(&ridge, (0.0, 60.0), (200.0, 60.0), &opts);
    ok(r["found"] == json!(true), "found over the pass");
    assert!(f(&r, "maxGrade") <= 0.15 + 1e-9, "grade kept {}", f(&r, "maxGrade"));
    let path = path_of(&r);
    let mut cross: Option<f64> = None;
    for i in 1..path.len() {
        let (a, b) = (path[i - 1], path[i]);
        if (a.x - 100.0) * (b.x - 100.0) <= 0.0 && a.x != b.x {
            cross = Some(a.y + ((b.y - a.y) * (100.0 - a.x)) / (b.x - a.x));
        }
    }
    ok(cross.is_some_and(|y| y.abs() <= 8.0), &format!("crosses the ridge at the pass, y = {cross:?}"));
    assert!(f(&r, "length") > 200.0 * 1.1, "a detour, not the straight 200: {}", f(&r, "length"));
    let hard = find_route(&ridge, (0.0, 60.0), (200.0, 60.0), &RouteOpts { cell: Some(4.0), max_grade: 0.01, ..Default::default() });
    assert_eq!(hard["found"], json!(false), "a 1% limit cannot cross even the pass: {}", hard["reason"]);
}

#[test]
fn the_curve_limit_is_kept() {
    let r = find_route(&flat, (0.0, 0.0), (300.0, 120.0), &RouteOpts { cell: Some(5.0), min_radius: 60.0, ..Default::default() });
    ok(r["found"] == json!(true), "found with a curve limit");
    assert!(f(&r, "minRadius") >= 60.0 * 0.999, "curve limit kept, smallest radius {}", f(&r, "minRadius"));
    assert!(f(&r, "K") >= 3.0, "finer headings for the radius K={}", f(&r, "K"));
    let r2 = find_route(&flat, (0.0, 0.0), (300.0, 120.0), &RouteOpts { cell: Some(5.0), ..Default::default() });
    ok(r2["found"] == json!(true), "found without the limit");
    let mr = r2.get("minRadius").and_then(Value::as_f64);
    let _ = mr;
    ok(f(&r2, "K") < f(&r, "K"), &format!("without the limit the heading set is coarser (K {} vs {})", f(&r2, "K"), f(&r, "K")));
    let path = path_of(&r2);
    assert_eq!(route_profile(&path).len(), path.len());
    assert!(!route_curves(&path).is_empty() || r2["minRadius"].is_null());
}

#[test]
fn a_forbidden_wall_is_gone_through_the_gap_or_refused() {
    let wall = json!([{ "x": 140, "y": -150 }, { "x": 160, "y": -150 }, { "x": 160, "y": 30 }, { "x": 140, "y": 30 }]);
    let wall2 = json!([{ "x": 140, "y": 60 }, { "x": 160, "y": 60 }, { "x": 160, "y": 200 }, { "x": 140, "y": 200 }]);
    let opts = RouteOpts {
        cell: Some(5.0),
        forbid: vec![(poly(&wall), None), (poly(&wall2), None)],
        bounds: Some([-40.0, -100.0, 340.0, 190.0]),
        ..Default::default()
    };
    let r = find_route(&flat, (0.0, 150.0), (300.0, 150.0), &opts);
    ok(r["found"] == json!(true), "found through the gap");
    let path = path_of(&r);
    let mut inside = false;
    for i in 1..path.len() {
        let a = path[i - 1];
        let p = path[i];
        let mut t = 0.0;
        while t <= 1.0 {
            let x = a.x + (p.x - a.x) * t;
            let y = a.y + (p.y - a.y) * t;
            if x > 141.0 && x < 159.0 && ((y > -149.0 && y < 29.0) || (y > 61.0 && y < 199.0)) {
                inside = true;
            }
            t += 0.02;
        }
    }
    ok(!inside, "never enters the wall");
    let closed = json!([{ "x": 140, "y": -150 }, { "x": 160, "y": -150 }, { "x": 160, "y": 200 }, { "x": 140, "y": 200 }]);
    let r2 = find_route(
        &flat,
        (0.0, 150.0),
        (300.0, 150.0),
        &RouteOpts { cell: Some(5.0), forbid: vec![(poly(&closed), None)], ..Default::default() },
    );
    assert_eq!(r2["found"], json!(false), "a closed wall cannot be crossed: {}", r2["reason"]);
}

#[test]
fn a_bog_is_skirted_when_going_round_is_cheaper() {
    let bog = json!([{ "x": 100, "y": -40 }, { "x": 200, "y": -40 }, { "x": 200, "y": 40 }, { "x": 100, "y": 40 }]);
    let r =
        find_route(&flat, (0.0, 0.0), (300.0, 0.0), &RouteOpts { cell: Some(5.0), avoid: vec![(poly(&bog), 10.0)], ..Default::default() });
    ok(r["found"] == json!(true), "found round the bog");
    let path = path_of(&r);
    ok(!path.iter().any(|p| p.x > 105.0 && p.x < 195.0 && p.y.abs() < 35.0), "goes round the bog");
    let r2 =
        find_route(&flat, (0.0, 0.0), (300.0, 0.0), &RouteOpts { cell: Some(5.0), avoid: vec![(poly(&bog), 1.05)], ..Default::default() });
    ok(r2["found"] == json!(true), "found across the mild dislike");
    assert!(f(&r2, "length") < 310.0, "a mild dislike is crossed: {}", f(&r2, "length"));
}

#[test]
fn the_earthwork_is_w_squared_s_over_four_per_unit() {
    let slope = |x: f64, y: f64| if (-50.0..=500.0).contains(&x) && (-150.0..=150.0).contains(&y) { Some(10.0 - 0.1 * y) } else { None };
    let r = find_route(
        &slope,
        (0.0, 0.0),
        (200.0, 0.0),
        &RouteOpts { cell: Some(5.0), width: 10.0, side_slope: 0.0, earth_cost: 0.0001, ..Default::default() },
    );
    ok(r["found"] == json!(true), "found on the slope");
    near(f(&r, "earthwork") / f(&r, "length"), 2.5, 0.15, "earthwork per unit length = w²·s/4");
    // routeStats by hand on a two-point path
    let p = vec![Pt3 { x: 0.0, y: 0.0, z: 10.0 }, Pt3 { x: 100.0, y: 0.0, z: 10.0 }];
    let st = route_stats(&p, &slope, &RouteOpts { width: 10.0, side_slope: 0.0, ..Default::default() });
    near(st.cut + st.fill, 250.0, 1e-6, "the two-point path's earthwork is 250 over 100");
    near(st.fill, 0.0, 1e-6, "the centre profile at the ground height is all cut");
}

#[test]
fn the_route_dialog_settings_become_the_engine_options() {
    // saved('eg71', defaults): the defaults overlaid with a saved object
    let st = cc_civil::route::ui_state(Some(&json!({ "fx": 1, "grade": 12 })));
    assert_eq!(st["fx"], json!(1));
    assert_eq!(st["grade"], json!(12));
    assert_eq!(st["width"], json!(0.0), "the default width");
    assert_eq!(st["side"], json!(3.0), "the default side slope");
    assert_eq!(st["cell"], json!(0.0));
    let d = cc_civil::route::ui_state(None);
    assert_eq!(d["fx"], json!(""), "the empty start x the dialog starts with");
    // go: grade percent -> maxGrade, radius -> minRadius, side -> sideSlope, earth per vol unit -> earthCost
    let o = cc_civil::route::ui_options(&json!({ "cell": 5, "grade": 12, "radius": 40, "width": 10, "side": 2.5, "earth": 5.4 }), 27.0);
    assert_eq!(o.cell, Some(5.0));
    near(o.max_grade, 0.12, 1e-12, "the dialog's grade percent becomes the rise / run");
    near(o.min_radius, 40.0, 1e-12, "the radius");
    near(o.width, 10.0, 1e-12, "the roadway width");
    near(o.side_slope, 2.5, 1e-12, "the side slope");
    near(o.earth_cost, 5.4 / 27.0, 1e-12, "5.4 cubic yards of earth cost is 0.2 per cubic foot");
    // metres: the volume factor is 1
    near(cc_civil::route::ui_options(&json!({ "earth": 5.4 }), 1.0).earth_cost, 5.4, 1e-12, "metres keep the earth cost");
    // the state's defaults when a field is missing, and no clamp on a typed value
    let m = cc_civil::route::ui_options(&json!({}), 27.0);
    near(m.max_grade, 0.08, 1e-12, "default grade 8 %");
    assert_eq!(m.cell, None, "cell 0 is the automatic grid");
    assert_eq!(m.width, 0.0);
    assert_eq!(m.min_radius, 0.0);
    near(m.side_slope, 3.0, 1e-12, "default side slope 3:1");
    assert_eq!(m.earth_cost, 0.0, "no earth cost by default");
    let z = cc_civil::route::ui_options(&json!({ "cell": -1, "grade": -5, "earth": -2 }), 27.0);
    assert_eq!(z.cell, None, "a non-positive cell falls back to the engine's distance rule");
    near(z.max_grade, -0.05, 1e-12, "the dialog passes a typed negative grade through (the search then refuses every step)");
    assert_eq!(z.earth_cost, 0.0, "a non-positive earth cost is 0");
    near(
        cc_civil::route::ui_options(&json!({ "width": -3 }), 27.0).width,
        -3.0,
        1e-12,
        "a negative width is passed through and ignored by the search",
    );
    // ui_points: the go precheck (all four finite, start x and end x not the empty string)
    assert_eq!(cc_civil::route::ui_points(&json!({})), None, "the default empty start x is refused");
    assert_eq!(cc_civil::route::ui_points(&json!({ "fx": "", "fy": 0, "tx": 10, "ty": 0 })), None, "empty fx");
    assert_eq!(cc_civil::route::ui_points(&json!({ "fx": 0, "fy": 0, "tx": "", "ty": 0 })), None, "empty tx");
    assert_eq!(cc_civil::route::ui_points(&json!({ "fx": "x", "fy": 0, "tx": 10, "ty": 0 })), None, "not a number");
    assert_eq!(
        cc_civil::route::ui_points(&json!({ "fx": "1.5", "fy": 2, "tx": 10, "ty": "4" })),
        Some(((1.5, 2.0), (10.0, 4.0))),
        "numeric strings are read as Number() does"
    );
}

#[test]
fn the_route_dialog_runs_and_lists_its_result() {
    let ui = json!({ "fx": 0, "fy": 0, "tx": 300, "ty": 100, "grade": 8, "radius": 0, "width": 0, "side": 3, "earth": 0, "cell": 5 });
    let r = cc_civil::route::ui_run(&flat, &ui, "ft");
    assert_eq!(r["ok"], json!(true), "found: {}", r["status"]);
    assert_eq!(r["statusKey"], json!("eg.rt.done"));
    let summary = r["summary"].as_array().unwrap();
    let keys: Vec<&str> = summary.iter().filter_map(|x| x["key"].as_str()).collect();
    assert_eq!(keys, ["eg.rt.len", "eg.rt.maxg", "eg.rt.minr"], "no cut / fill when the width is 0");
    assert_eq!(summary[0]["label"], json!("Length"));
    let len_txt = summary[0]["value"].as_str().unwrap();
    let len_fixed = cc_civil::js::to_fixed(r["result"]["length"].as_f64().unwrap(), 0);
    assert!(len_txt.starts_with(&format!("{len_fixed} ft")), "the length in feet, rounded: {len_txt}");
    assert!(len_txt.contains("ends ") && len_txt.contains("from the point you gave"), "the end gap is noted over half a cell: {len_txt}");
    assert_eq!(summary[1]["value"], json!("0.0 %"), "the steepest grade in percent, one decimal");
    if r["result"]["minRadius"].is_null() {
        assert_eq!(summary[2]["value"], json!("none (straight)"), "a straight path has no curve");
    } else {
        let mr = cc_civil::units::fixed(r["result"]["minRadius"].as_f64().unwrap(), 0);
        assert_eq!(summary[2]["value"], json!(format!("{mr} ft")), "the tightest curve in feet");
    }
    // the profile and the point table
    let prof = r["profile"].as_array().unwrap();
    let pts = r["points"].as_array().unwrap();
    assert_eq!(prof.len(), pts.len());
    assert!(pts.len() >= 2);
    assert_eq!(pts[0][0], json!("1"), "the point number");
    assert_eq!(pts[0][1], json!("0.0"), "x, one decimal");
    assert_eq!(pts[0][4], json!("0"), "distance from the start, zero decimals");
    // the CSV: header + one line per point, CRLF
    let csv = r["csv"].as_str().unwrap();
    assert!(csv.starts_with("point,x,y,z,station\r\n1,0.000,0.000,"), "the CSV header and first point: {}", &csv[..csv.len().min(60)]);
    assert_eq!(csv.lines().count(), pts.len() + 1);
    // a width adds cut and fill volumes, and an ft project shows cubic yards
    let ui2 = json!({ "fx": 0, "fy": 0, "tx": 300, "ty": 100, "width": 10, "cell": 5 });
    let slope = |x: f64, y: f64| if (-50.0..=500.0).contains(&x) && (-150.0..=150.0).contains(&y) { Some(10.0 - 0.1 * y) } else { None };
    let r2 = cc_civil::route::ui_run(&slope, &ui2, "ft");
    assert_eq!(r2["ok"], json!(true));
    let s2 = r2["summary"].as_array().unwrap();
    let keys2: Vec<&str> = s2.iter().filter_map(|x| x["key"].as_str()).collect();
    assert_eq!(keys2, ["eg.rt.len", "eg.rt.maxg", "eg.rt.minr", "eg.rt.cut", "eg.rt.fill"]);
    assert!(s2[3]["value"].as_str().unwrap().ends_with(" cu yd"), "the cut volume: {}", s2[3]["value"]);
    // a same-point run fails with the dialog's own word
    let same = cc_civil::route::ui_run(&flat, &json!({ "fx": 5, "fy": 5, "tx": 5, "ty": 5 }), "m");
    assert_eq!(same["ok"], json!(false));
    assert_eq!(same["statusKey"], json!("eg.rt.fail.same"));
    assert_eq!(same["status"], json!("Start and end are the same point."));
    // a missing end is needpts
    let need = cc_civil::route::ui_run(&flat, &json!({ "fx": 5, "fy": 5 }), "m");
    assert_eq!(need["statusKey"], json!("eg.rt.needpts"));
    assert_eq!(need["status"], json!("Give a start and an end point first."));
    // an unreachable grade refusal maps to its own key, an unknown reason to unreachable
    let bad = cc_civil::route::ui_run(&slope, &json!({ "fx": 10, "fy": 0, "tx": 10, "ty": 100, "grade": 0.0001, "cell": 5 }), "m");
    assert_eq!(bad["ok"], json!(false));
    assert_eq!(bad["statusKey"], json!("eg.rt.fail.unreachable"));
    assert_eq!(cc_civil::route::ui_failure_key("off-ground"), "off-ground");
    assert_eq!(cc_civil::route::ui_failure_key("forbidden-end"), "forbidden-end");
    assert_eq!(cc_civil::route::ui_failure_key("unreachable-curve"), "unreachable-curve");
    assert_eq!(cc_civil::route::ui_failure_key("weird"), "unreachable");
}

#[test]
fn a_route_makes_an_alignment_and_the_tool_sets_its_ends() {
    let p = vec![Pt3 { x: 0.0, y: 0.0, z: 0.0 }, Pt3 { x: 10.0, y: 0.0, z: 0.0 }, Pt3 { x: 10.0, y: 10.0, z: 0.0 }];
    let pis = cc_civil::route::ui_alignment_pis(&p, 5.0);
    assert_eq!(pis.len(), 3);
    assert_eq!(pis[0]["r"], json!(0.0), "the start has no radius");
    near(pis[1]["r"].as_f64().unwrap(), 5.0, 1e-12, "a right turn with 10 unit legs takes the requested radius");
    assert_eq!(pis[2]["r"], json!(0.0), "the end has no radius");
    assert_eq!(pis[1]["x"], json!(10.0));
    let wide = cc_civil::route::ui_alignment_pis(&p, 20.0);
    near(wide[1]["r"].as_f64().unwrap(), 5.0, 1e-12, "the radius is clamped to the legs (l / 2 for a right angle)");
    let sharp = cc_civil::route::ui_alignment_pis(&p, 0.0);
    assert!(sharp.iter().all(|x| x["r"] == json!(0.0)), "radius 0 leaves every corner sharp");
    // the legs are shorter than the requested radius: 2 / (2 tan(45 deg)) = 1
    let short = vec![Pt3 { x: 0.0, y: 0.0, z: 0.0 }, Pt3 { x: 2.0, y: 0.0, z: 0.0 }, Pt3 { x: 2.0, y: 2.0, z: 0.0 }];
    near(cc_civil::route::ui_alignment_pis(&short, 9.0)[1]["r"].as_f64().unwrap(), 1.0, 1e-12, "capped where the legs are too short");
    // the dialog's points are rounded to 2 decimals: run a wide angle whose radius has more
    let skew = vec![Pt3 { x: 0.0, y: 0.0, z: 0.0 }, Pt3 { x: 10.0, y: 0.0, z: 0.0 }, Pt3 { x: 5.0, y: 8.660254037844386, z: 0.0 }];
    let r = cc_civil::route::ui_alignment_pis(&skew, 5.0)[1]["r"].as_f64().unwrap();
    near(r, 2.89, 1e-9, "a 120 degree turn's clamped radius, rounded to 2 decimals: {r}");
    assert_eq!(cc_civil::route::ui_alignment_pis(&short, 9.0)[1]["r"], json!(1.0), "an exact value keeps its numeric form");
    // finish(tool, pts): first and last points, rounded to three decimals
    assert_eq!(cc_civil::route::ui_ends_from_tool(&[]), None, "no points: not finished");
    assert_eq!(cc_civil::route::ui_ends_from_tool(&[(1.0, 2.0)]), None, "one point: not finished");
    assert_eq!(
        cc_civil::route::ui_ends_from_tool(&[(1.23456, 2.00004), (50.0, 60.0), (99.9996, -0.0004)]),
        Some([1.235, 2.0, 100.0, 0.0]),
        "the first and last points become the ends, rounded to three decimals"
    );
}
