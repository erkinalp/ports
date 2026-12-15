//! test-civilcraft-intersection.mjs: intersections, striping and signs (intersection.js). The known answers: a 90° corner
//! with radius r has tangent r, arc πr/2; a 60° corner T = r/tan 30°; a 4-leg crossing of two 12 m roads with 9 m returns
//! has the cross plus four corner fills; ISD = 0.278·V·tg; a 3 m / 9 m dashed line over 120 m is 10 dashes / 30 m; the
//! double centre line has two lines.

use cc_civil::intersection::*;
use serde_json::{Value, json};

fn ok(c: bool, m: &str) {
    assert!(c, "{m}");
}
fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
}
fn p(x: f64, y: f64) -> P {
    P { x, y }
}
fn pat(v: &Value, k: &str) -> P {
    P { x: v[k]["x"].as_f64().unwrap(), y: v[k]["y"].as_f64().unwrap() }
}
fn at(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap()
}
fn pts_of(v: &Value) -> Vec<P> {
    v.as_array().unwrap().iter().map(|q| P { x: q["x"].as_f64().unwrap(), y: q["y"].as_f64().unwrap() }).collect()
}
fn fv(v: &Value, a: &str, k: &str) -> f64 {
    v[a][k].as_f64().unwrap()
}

#[test]
fn a_ninety_degree_fillet_and_a_sixty() {
    let f = corner_fillet(p(0.0, 0.0), p(1.0, 0.0), p(0.0, 1.0), 9.0, 0.05).unwrap();
    near(at(&f, "tangent"), 9.0, 1e-9, "90° tangent = r");
    near(at(&f, "length"), std::f64::consts::PI * 4.5, 1e-9, "90° arc length");
    let c = pat(&f, "centre");
    near(c.x, 9.0, 1e-9, "centre x");
    near(c.y, 9.0, 1e-9, "centre y");
    let arc = pts_of(&f["arc"]);
    near((arc[3].x - 9.0).hypot(arc[3].y - 9.0), 9.0, 1e-9, "arc on the circle");
    let g = corner_fillet(p(0.0, 0.0), p(1.0, 0.0), p((std::f64::consts::PI / 3.0).cos(), (std::f64::consts::PI / 3.0).sin()), 9.0, 0.05)
        .unwrap();
    near(at(&g, "tangent"), 9.0 / (std::f64::consts::PI / 6.0).tan(), 1e-9, "60° tangent length");
    near(at(&g, "angle"), std::f64::consts::PI - std::f64::consts::PI / 3.0, 1e-9, "60° sweep");
    ok(corner_fillet(p(0.0, 0.0), p(1.0, 0.0), p(-1.0, 0.0), 9.0, 0.05).is_none(), "a straight line has no fillet");
    let c3 = corner_compound3(p(0.0, 0.0), p(1.0, 0.0), p(0.0, 1.0), [18.0, 9.0, 18.0], 2.0 / 9.0, 0.05).unwrap();
    ok(c3["kind"] == json!("3c"), "the 3-centre return");
    assert!(at(&c3, "length") > 0.0);
}

#[test]
fn a_four_leg_crossing_and_a_t() {
    let legs: Value = (0..4)
        .map(
            |i| json!({ "bearing": f64::from(i) * std::f64::consts::FRAC_PI_2, "halfWidth": 6.0, "length": 40.0, "name": format!("L{i}") }),
        )
        .collect::<Vec<_>>()
        .into();
    let r = intersection(p(0.0, 0.0), &legs, 9.0, None, "simple");
    let by_hand = (80.0 * 12.0 + 80.0 * 12.0 - 144.0) + 4.0 * 9.0 * 9.0 * (1.0 - std::f64::consts::PI / 4.0);
    near(at(&r, "area"), by_hand, 0.5, "pavement area = cross plus four corner fills");
    near(at(&r, "curbLength"), 4.0 * std::f64::consts::PI * 4.5, 1e-6, "curb return length");
    ok(r["problems"].as_array().is_some_and(Vec::is_empty), "no problems");
    ok(r["corners"].as_array().unwrap().iter().all(|c| c["fillet"].is_object()), "four fillets");
    assert_eq!(r["corners"].as_array().unwrap().len(), 4);
    let tlegs: Value = (0..3)
        .map(|i| json!({ "bearing": f64::from(i) * std::f64::consts::FRAC_PI_2, "halfWidth": 6.0, "length": 40.0 }))
        .collect::<Vec<_>>()
        .into();
    let t = intersection(p(0.0, 0.0), &tlegs, 9.0, None, "simple");
    ok(t["corners"].as_array().unwrap().iter().filter(|c| c["fillet"].is_object()).count() == 2, "a T has two returns");
    near(at(&t, "curbLength"), 2.0 * std::f64::consts::PI * 4.5, 1e-6, "T curb length");
    let one = intersection(p(0.0, 0.0), &json!([{ "bearing": 0.0, "halfWidth": 6.0, "length": 10.0 }]), 9.0, None, "simple");
    assert_eq!(one["problems"][0]["code"], json!("int.legs"), "one leg refused");
    let longlegs: Value = (0..4)
        .map(|i| json!({ "bearing": f64::from(i) * std::f64::consts::FRAC_PI_2, "halfWidth": 6.0, "length": 5.0 }))
        .collect::<Vec<_>>()
        .into();
    let long = intersection(p(0.0, 0.0), &longlegs, 20.0, None, "simple");
    ok(long["problems"].as_array().unwrap().iter().any(|q| q["code"] == json!("int.radius.long")), "radius too long for the legs flagged");
}

#[test]
fn the_sight_distance_and_the_sight_triangle() {
    near(isd(60.0, 7.5, 0.0), 125.1, 0.05, "ISD 60 km/h 7.5 s");
    near(isd(60.0, 7.5, 2.0), 0.278 * 60.0 * 8.5, 1e-9, "ISD +0.5 s per lane");
    let tri = sight_triangle(p(0.0, 0.0), p(0.0, -1.0), p(1.0, 0.0), 10.0, 100.0);
    let obs = json!([
        [{ "x": 20, "y": -2 }, { "x": 30, "y": -2 }, { "x": 30, "y": -3 }, { "x": 20, "y": -3 }],
        [{ "x": 40, "y": 20 }, { "x": 50, "y": 20 }, { "x": 50, "y": 30 }, { "x": 40, "y": 30 }],
        [{ "x": -5, "y": -9 }, { "x": 5, "y": -9 }, { "x": 5, "y": -1 }, { "x": -5, "y": -1 }]
    ]);
    let hit = triangle_blocked(&tri, &obs);
    ok(hit.contains(&2) && !hit.contains(&1), "obstacle inside / outside the sight triangle");
}

#[test]
fn striping_on_a_straight_120_m_road() {
    let line = vec![p(0.0, 0.0), p(120.0, 0.0)];
    let o = offset_line(&line, 3.0);
    near(o[0].y, 3.0, 1e-9, "offset left");
    near(offset_line(&line, -3.0)[1].y, -3.0, 1e-9, "offset right");
    let bend = offset_line(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], -1.0);
    near(bend[1].x, 11.0, 1e-9, "mitred corner x (right of an east-then-north road)");
    near(bend[1].y, -1.0, 1e-9, "mitred corner y");
    let d = dash_segments(&line, 3.0, 9.0, 0.0, f64::INFINITY, 0.0);
    assert_eq!(d.len(), 10, "10 dashes in 120 m");
    let painted: f64 = d.iter().map(|seg| seg[1].x - seg[0].x).sum();
    near(painted, 30.0, 1e-9, "30 m painted");
    let plan = json!({ "lanesLeft": 2, "lanesRight": 2, "laneWidth": 3.6, "centre": "double", "edge": true });
    let r = stripe(&line, &plan);
    near(r["quantities"]["length"]["centre-double"].as_f64().unwrap(), 240.0, 1e-9, "double centre line = 2 × 120");
    near(r["quantities"]["length"]["lane-dashed"].as_f64().unwrap(), 60.0, 1e-9, "one dashed lane line each way");
    near(r["quantities"]["length"]["edge"].as_f64().unwrap(), 240.0, 1e-9, "edge lines both sides");
    let gap = stripe(
        &line,
        &json!({ "lanesLeft": 1, "lanesRight": 1, "laneWidth": 3.6, "centre": "double", "edge": true, "breaks": [{ "from": 50, "to": 70 }] }),
    );
    near(gap["quantities"]["length"]["edge"].as_f64().unwrap(), 200.0, 1e-9, "breaks at the intersection are left unpainted");
    let e = r["items"].as_array().unwrap().iter().find(|q| q["kind"] == json!("edge") && q["tag"] == json!("L")).unwrap();
    near(e["pts"][0]["y"].as_f64().unwrap(), 7.2, 1e-9, "left edge line at 2 lanes");
    let _ = fv(&r, "quantities", "total");
}

#[test]
fn crosswalks_and_signs() {
    let cw = crosswalk(p(0.0, 0.0), p(0.0, 1.0), 7.2, &json!({ "style": "continental", "bar": 0.4, "gap": 0.6, "length": 3.0 }));
    assert_eq!(cw.len(), ((7.2_f64 + 0.6) / 1.0).floor() as usize, "continental bar count");
    assert_eq!(crosswalk(p(0.0, 0.0), p(0.0, 1.0), 7.2, &json!({ "style": "ladder" })).len(), 2, "ladder has two long bars");
    let line = vec![p(0.0, 0.0), p(100.0, 0.0)];
    let s = signs_for(
        &line,
        &json!({ "signs": [{ "kind": "stop", "station": 100, "side": "R", "offset": 2.5 }], "repeat": [{ "kind": "speed", "every": 40, "side": "R", "offset": 3, "from": 0, "to": 80 }] }),
    );
    assert_eq!(s["counts"]["stop"], json!(1));
    assert_eq!(s["counts"]["speed"], json!(3));
    let st = s["signs"].as_array().unwrap().iter().find(|q| q["kind"] == json!("stop")).unwrap();
    near(st["y"].as_f64().unwrap(), -2.5, 1e-9, "right-side sign sits right of travel");
    near(st["x"].as_f64().unwrap(), 100.0, 1e-9, "stop sign at the station");
}
