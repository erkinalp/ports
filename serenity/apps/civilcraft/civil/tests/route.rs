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
