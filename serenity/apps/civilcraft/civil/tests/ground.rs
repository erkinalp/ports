//! cc-civil's `ground-surface.js` against the values in the frozen 0.14.0 test `tests/bin/test-civilcraft-ground.mjs`
//! (levels, checks, simplify, placement, contours → surface, flat triangles), minus the drone cloud and ground-classify
//! sections whose modules are not ported yet.

use cc_civil::geo::{P2, P3};
use cc_civil::ground_surface::{self as gs, ContourOpts};
use cc_civil::js::{J, JsMath};
use cc_civil::tin::ZPt;
use serde_json::{Value, json};

fn run(calls: Value) -> Vec<Value> {
    let out = cc_civil::script::run(&json!({ "calls": calls }));
    out.as_array().cloned().unwrap_or_default()
}
fn ok(v: &Value) -> &Value {
    assert!(v.get("err").is_none(), "call failed: {v}");
    &v["ok"]
}
fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b} (±{tol})");
}
fn line(z: Option<f64>, xy: &[(f64, f64)]) -> Value {
    let pts: Vec<Value> = xy.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
    match z {
        Some(z) => json!({ "z": z, "pts": pts }),
        None => json!({ "pts": pts }),
    }
}

#[test]
fn levels_checks_simplify_and_placement() {
    let r = run(json!([
        { "op": "ground.levelOf", "args": [{ "pts": [{ "x": 0, "y": 0, "z": 5 }, { "x": 1, "y": 0, "z": 5 }] }] },
        { "op": "ground.levelOf", "args": [{ "pts": [{ "x": 0, "y": 0, "z": 5 }, { "x": 1, "y": 0, "z": 6 }] }] },
        { "op": "ground.levelOf", "args": [{ "pts": [{ "x": 0, "y": 0, "z": 0 }, { "x": 1, "y": 0, "z": 0 }] }] },
        { "op": "ground.levelOf", "args": [{ "z": 12, "pts": [] }] },
    ]));
    near(ok(&r[0]).as_f64().unwrap_or(f64::NAN), 5.0, 0.0, "shared vertex elevation");
    assert!(ok(&r[1]).is_null(), "varying vertex elevations are not a contour level");
    assert!(ok(&r[2]).is_null(), "all-zero = plan linework");
    near(ok(&r[3]).as_f64().unwrap_or(f64::NAN), 12.0, 0.0, "typed level wins");
    let ls = vec![line(None, &[(0.0, 0.0), (1.0, 0.0)]), line(None, &[(0.0, 1.0), (1.0, 1.0)]), line(None, &[(0.0, 2.0), (1.0, 2.0)])];
    let p = gs::assign_pick(&ls, &[json!(2), json!(0), json!(1), json!(0)], 100.0, 5.0);
    assert_eq!(p[2]["z"], json!(100.0));
    assert_eq!(p[0]["z"], json!(105.0));
    assert_eq!(p[1]["z"], json!(110.0));
    let t = gs::assign_typed(&ls, Some(&json!({ "1": 42 })));
    assert_eq!(t[1]["z"], json!(42.0));
    assert!(t[0].get("z").is_none());

    let a = line(Some(10.0), &[(0.0, 0.0), (10.0, 10.0)]);
    let b = line(Some(11.0), &[(0.0, 10.0), (10.0, 0.0)]);
    let c = gs::check_contours(&[a.clone(), b], 1.0, 0.0, 1e-6, 500);
    let x = c.iter().find(|i| i["code"] == json!("crossing")).expect("a crossing");
    near(x["x"].as_f64().unwrap_or(0.0), 5.0, 1e-9, "crossing x");
    near(x["y"].as_f64().unwrap_or(0.0), 5.0, 1e-9, "crossing y");
    near(x["z"].as_f64().unwrap_or(0.0), 10.0, 0.0, "z");
    near(x["zb"].as_f64().unwrap_or(0.0), 11.0, 0.0, "zb");
    assert!(
        gs::check_contours(&[a.clone(), line(Some(10.0), &[(0.0, 10.0), (10.0, 0.0)])], 0.0, 0.0, 1e-6, 500)
            .iter()
            .any(|i| i["code"] == json!("samelevel"))
    );
    let d = gs::check_contours(&[a.clone(), line(Some(10.0), &[(10.0, 10.0), (0.0, 0.0)])], 0.0, 0.0, 1e-6, 500);
    assert!(d.iter().any(|i| i["code"] == json!("duplicate") && i["a"] == json!(1) && i["b"] == json!(0)));
    assert!(
        gs::check_contours(&[line(Some(10.5), &[(0.0, 0.0), (1.0, 0.0)])], 1.0, 0.0, 1e-6, 500)
            .iter()
            .any(|i| i["code"] == json!("offgrid"))
    );
    assert!(gs::check_contours(&[line(Some(10.0), &[(0.0, 0.0), (1.0, 0.0)])], 5.0, 0.0, 1e-6, 500).is_empty());
    let e =
        gs::check_contours(&[line(None, &[(0.0, 0.0), (1.0, 0.0)]), json!({ "z": 3, "pts": [{ "x": 0, "y": 0 }] })], 0.0, 0.0, 1e-6, 500);
    assert!(e.iter().any(|i| i["code"] == json!("noz") && i["a"] == json!(0)));
    assert!(e.iter().any(|i| i["code"] == json!("short") && i["a"] == json!(1)));
    let self_c = gs::check_contours(&[line(Some(5.0), &[(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)])], 0.0, 0.0, 1e-6, 500);
    assert!(self_c.iter().any(|i| i["code"] == json!("crossing") || i["code"] == json!("samelevel")), "a line crossing itself");
    assert!(
        gs::check_contours(&[line(Some(5.0), &[(0.0, 0.0), (5.0, 5.0)]), line(Some(6.0), &[(5.0, 5.0), (9.0, 1.0)])], 0.0, 0.0, 1e-6, 500)
            .is_empty(),
        "meeting at an end is not a crossing"
    );

    // simplify: a straight run collapses, the corner and z stay
    let pts: Vec<P3> = (0..=4).map(|i| P3 { x: f64::from(i), y: 0.0, z: 7.0 }).chain([P3 { x: 4.0, y: 3.0, z: 7.0 }]).collect();
    let s = gs::simplify_line(&pts, 0.01);
    assert_eq!(s.len(), 3);
    assert_eq!((s[1].x, s[1].y, s[1].z), (4.0, 0.0, 7.0));
    // placement: scale, rotation and shift recovered exactly
    let tf =
        |p: P2| (2.5f64 * (0.7f64.jcos() * p.x - 0.7f64.jsin() * p.y) + 1000.0, 2.5 * (0.7f64.jsin() * p.x + 0.7f64.jcos() * p.y) - 200.0);
    let a = P2 { x: 10.0, y: 20.0 };
    let b = P2 { x: 110.0, y: 70.0 };
    let (ta, tb) = (tf(a), tf(b));
    let pl = gs::place_by_two_points(a, b, P2 { x: ta.0, y: ta.1 }, P2 { x: tb.0, y: tb.1 }).expect("a placement");
    near(pl.k, 2.5, 1e-12, "scale");
    near(pl.rot, 0.7, 1e-12, "rotation");
    let q = pl.apply(P3 { x: 33.0, y: -12.0, z: 4.0 });
    let tq = tf(P2 { x: 33.0, y: -12.0 });
    assert!((q.x - tq.0).hypot(q.y - tq.1) < 1e-9 && q.z == 4.0);
    assert!(gs::place_by_two_points(a, a, b, b).is_none(), "two equal points give nothing");
}

fn contour_lines_plane() -> Vec<Value> {
    (0..=10)
        .map(|k| line(Some(100.0 + f64::from(k)), &[(10.0 * f64::from(k), 0.0), (10.0 * f64::from(k), 50.0), (10.0 * f64::from(k), 100.0)]))
        .collect()
}

fn opts(interval: f64, fix_flat: bool, drop_crossing: bool, extra_points: Vec<ZPt>) -> ContourOpts {
    ContourOpts { interval, base: 0.0, simplify: 0.0, drop_crossing, fix_flat, boundary: None, max_edge: 0.0, extra_points }
}

#[test]
fn contours_to_ground_surface_and_the_flat_fix() {
    // a plane z = 100 + 0.1 x: vertical contour lines every 1 m
    let plane = contour_lines_plane();
    let r = gs::ground_from_contours(&plane, &opts(1.0, true, false, Vec::new())).expect("contours build");
    let surf = r.ground.built.surface.as_ref().expect("a surface");
    assert!(r.issues.is_empty(), "plane contours build with no issues");
    let mut worst: f64 = 0.0;
    for (x, y) in [(5.0, 5.0), (37.0, 61.0), (88.3, 99.0), (50.0, 0.5)] {
        let z = surf.elevation_at(x, y, 1e-9).unwrap_or(f64::NAN);
        worst = worst.max((z - (100.0 + 0.1 * x)).abs());
    }
    assert!(worst < 1e-9, "a planar slope is exact between its contours (worst {worst})");
    assert_eq!(r.breaklines.len(), 11);
    for b in &r.breaklines {
        let zs: Vec<f64> = b["pts"].as_array().cloned().unwrap_or_default().iter().map(|p| p["z"].as_f64().unwrap_or(0.0)).collect();
        assert!(zs.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-12), "each contour is a flat breakline");
    }
    // a bad line is left out when asked
    let mut bad = plane.clone();
    bad.push(line(Some(103.0), &[(0.0, 45.0), (100.0, 45.0)]));
    let r2 = gs::ground_from_contours(&bad, &opts(1.0, true, true, Vec::new())).expect("contours build");
    assert!(r2.issues.iter().any(|i| i["code"] == json!("crossing")));
    assert_eq!(r2.dropped, vec![11], "the stray line is left out");
    assert_eq!(r2.used.len(), 11, "the 11 contours stay");

    // ridge: z = 100 − 0.0002 x²; contours at 91, 94, 97 (two sides each)
    let f = |x: f64, _y: f64| 100.0 - 0.0002 * x * x;
    let mut rid = Vec::new();
    for z in [91.0_f64, 94.0, 97.0] {
        let x = ((100.0 - z) / 0.0002).sqrt();
        for s in [-1.0, 1.0] {
            rid.push(line(Some(z), &[(s * x, 0.0), (s * x, 100.0), (s * x, 200.0)]));
        }
    }
    let rms = |surf: &cc_civil::tin::Surface, xmax: f64| -> (f64, f64) {
        let mut n = 0.0;
        let mut s2 = 0.0;
        let mut mx: f64 = 0.0;
        let mut x = -xmax + 1.0;
        while x < xmax {
            let mut y = 3.0;
            while y < 200.0 {
                if let Some(z) = surf.elevation_at(x, y, 1e-9) {
                    let e = z - f(x, y);
                    n += 1.0;
                    s2 += e * e;
                    mx = mx.max(e.abs());
                }
                y += 7.0;
            }
            x += 5.0;
        }
        ((s2 / n).sqrt(), mx)
    };
    let xmax = (9.0f64 / 0.0002).sqrt();
    let off = gs::ground_from_contours(&rid, &opts(3.0, false, false, Vec::new())).expect("ridge off");
    let on = gs::ground_from_contours(&rid, &opts(3.0, true, false, Vec::new())).expect("ridge on");
    let a = rms(off.ground.built.surface.as_ref().expect("off surface"), xmax);
    let b = rms(on.ground.built.surface.as_ref().expect("on surface"), xmax);
    assert!(on.ground.flat_points > 0, "flat triangles found on the ridge top");
    assert!(b.0 < a.0, "the fix lowers the RMS error ({} → {} m)", a.0, b.0);
    assert!(b.1 <= 3.0001, "and never off by more than one interval (max {})", b.1);
    // hill: z = 50 − 0.01 r², rings every 2 m from 48 down to 30
    let h = |x: f64, y: f64| 50.0 - 0.01 * (x * x + y * y);
    let mut hill = Vec::new();
    let mut z: f64 = 48.0;
    while z >= 30.0 {
        let r = ((50.0 - z) / 0.01).sqrt();
        let mut pts = Vec::new();
        for i in 0..48 {
            let a = f64::from(i) * std::f64::consts::PI / 24.0;
            pts.push(json!({ "x": r * a.cos(), "y": r * a.sin() }));
        }
        hill.push(json!({ "z": z, "closed": true, "pts": pts }));
        z -= 2.0;
    }
    let hoff = gs::ground_from_contours(&hill, &opts(2.0, false, false, Vec::new())).expect("hill off");
    let hon = gs::ground_from_contours(&hill, &opts(2.0, true, false, Vec::new())).expect("hill on");
    let hr = |surf: &cc_civil::tin::Surface| -> f64 {
        let mut n = 0.0;
        let mut s2 = 0.0;
        let mut x = -40.0;
        while x <= 40.0 {
            let mut y = -40.0;
            while y <= 40.0 {
                if x * x + y * y <= 42.0 * 42.0
                    && let Some(zz) = surf.elevation_at(x, y, 1e-9)
                {
                    n += 1.0;
                    s2 += (zz - h(x, y)).powi(2);
                }
                y += 2.0;
            }
            x += 2.0;
        }
        (s2 / n).sqrt()
    };
    let ha = hr(hoff.ground.built.surface.as_ref().expect("hill off surface"));
    let hb = hr(hon.ground.built.surface.as_ref().expect("hill on surface"));
    assert!(hb <= ha, "hill: the fix does not make it worse ({ha} → {hb} m)");
    let top = hon.ground.built.surface.as_ref().and_then(|s| s.elevation_at(0.0, 0.0, 1e-9)).unwrap_or(f64::NAN);
    assert!(top > 48.0 && top < 51.0, "hill top is above the highest ring and near the truth ({top})");
}

#[test]
fn script_ops_build_and_thin() {
    let r = run(json!([
        { "op": "ground.groundFromContours", "args": [contour_lines_plane(), { "interval": 1 }], "as": "S" },
        { "op": "surface.elevationAt", "self": "S", "args": [50.0, 25.0] },
        { "op": "ground.buildGround", "args": [{ "points": [
            { "x": 0, "y": 0, "z": 1 }, { "x": 1, "y": 0, "z": 2 }, { "x": 0, "y": 1, "z": 3 }, { "x": 2, "y": 2, "z": 4 },
            { "x": 10, "y": 0, "z": 2 }, { "x": 11, "y": 0, "z": 2.1 }, { "x": 10, "y": 1, "z": 1.9 },
            { "x": 0, "y": 10, "z": 3 }, { "x": 1, "y": 10, "z": 3.1 }, { "x": 0, "y": 11, "z": 2.9 }], "spacing": 5, "mode": "nearest" }] },
        { "op": "ground.placeByTwoPoints", "args": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }, { "x": 0, "y": 0 }, { "x": 2, "y": 0 }] },
    ]));
    let g = ok(&r[0]);
    assert!(g["surface"].is_object(), "a surface");
    assert_eq!(g["issues"], json!([]));
    assert_eq!(g["thinned"], Value::Null, "groundFromContours carries no thinned key (removed)");
    near(ok(&r[1]).as_f64().unwrap_or(f64::NAN), 105.0, 1e-9, "surface.elevationAt at x=50");
    let b = ok(&r[2]);
    assert!(b["surface"].is_object());
    let th = &b["thinned"];
    assert!(
        th["seen"].as_f64().unwrap_or(0.0) > 0.0 && th["kept"].as_f64().unwrap_or(0.0) > 0.0 && th["kept"].as_f64().unwrap_or(0.0) < 7.0,
        "buildGround thins first: {th}"
    );
    assert!(b["report"]["flatPoints"].is_number());
    let pl = ok(&r[3]);
    near(pl["k"].as_f64().unwrap_or(0.0), 2.0, 1e-12, "placement scale");
    near(pl["rot"].as_f64().unwrap_or(f64::NAN), 0.0, 1e-12, "placement rotation");
    // the JSON of a surface survives (surface_view shape)
    assert!(g["surface"].get("tris").is_some());
    let _ = P3 { x: 0.0, y: 0.0, z: 0.0 }.j();
}
