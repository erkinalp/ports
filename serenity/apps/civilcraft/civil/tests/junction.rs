//! junction.js: nominal widths, segment crossings, tangent crossing, the T and crossing junction search, pad ends, the
//! built corridor's body outline / lines, and the pad / body elevation.

use cc_civil::alignment::{Pi, build_alignment};
use cc_civil::junction::*;
use serde_json::{Value, json};

fn al(a: (f64, f64), b: (f64, f64)) -> cc_civil::alignment::Alignment {
    build_alignment(&[Pi { x: a.0, y: a.1, r: 0.0, ..Default::default() }, Pi { x: b.0, y: b.1, r: 0.0, ..Default::default() }], 0.0)
}
fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
}
fn at(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(f64::NAN)
}
fn road(key: &str, al_id: &str, a: (f64, f64), b: (f64, f64), from: f64, to: f64) -> Road {
    let w = nominal_widths(&json!({ "lane": 12.0, "shoulder": 4.0 }), "ft");
    Road { key: key.into(), al_id: al_id.into(), al: al(a, b), from, to, w }
}

#[test]
fn the_nominal_widths_come_from_the_parts() {
    let simple = nominal_widths(&json!({ "lane": 12.0, "shoulder": 4.0 }), "ft");
    assert_eq!(simple["L"]["pave"], json!(12.0));
    assert_eq!(simple["L"]["body"], json!(16.0));
    let asm = json!({ "parts": {
        "L": [{ "type": "lane", "w": 12 }, { "type": "gutter", "w": 1 }, { "type": "lane", "w": 12 }, { "type": "gutter", "w": 1 }, { "type": "curb", "w": 1 }, { "type": "daylight", "w": 10 }],
        "R": [{ "type": "lane", "w": 12 }, { "type": "daylight", "w": 10 }]
    }});
    let w = nominal_widths(&asm, "ft");
    assert_eq!(w["L"]["pave"], json!(27.0), "lanes + the gutter / curb after them");
    assert_eq!(w["L"]["body"], json!(27.0), "everything before the daylight");
    assert_eq!(w["R"]["pave"], json!(12.0));
    // a template assembly falls back to the simple lane / shoulder
    let t = nominal_widths(&json!({ "lane": 10.0, "shoulder": 2.0, "regions": [{ "from": 0 }] }), "ft");
    assert_eq!(t["L"]["body"], json!(12.0));
}

#[test]
fn the_segment_crossings_and_the_tangent_crossing() {
    let sq = [P { x: -5.0, y: -5.0 }, P { x: 5.0, y: -5.0 }, P { x: 5.0, y: 5.0 }, P { x: -5.0, y: 5.0 }];
    let u = seg_crossings(P { x: -10.0, y: 0.0 }, P { x: 10.0, y: 0.0 }, &sq);
    assert_eq!(u.len(), 2, "two crossings");
    near(u[0], 0.25, 1e-12, "first");
    near(u[1], 0.75, 1e-12, "second");
    let a = al((0.0, 0.0), (100.0, 0.0));
    let b = al((40.0, -50.0), (40.0, 50.0));
    let x = tangent_cross(&a, 40.0, &b, 50.0).expect("crossing tangents");
    near(at(&x, "staA"), 40.0, 1e-9, "A's station at the tangent crossing");
    near(at(&x, "staB"), 50.0, 1e-9, "B's station");
    near(at(&x, "x"), 40.0, 1e-9, "x");
    near(at(&x, "y"), 0.0, 1e-9, "y");
    assert!(tangent_cross(&a, 10.0, &al((0.0, 5.0), (100.0, 5.0)), 20.0).is_none(), "parallel tangents have no crossing");
}

#[test]
fn a_t_junction_and_a_crossing() {
    let a = road("A", "a1", (0.0, 0.0), (100.0, 0.0), 0.0, 100.0);
    let b = road("B", "a2", (40.0, -60.0), (40.0, 0.0), 0.0, 60.0);
    let j = find_junctions(&[a.clone(), b.clone()], "ft");
    assert_eq!(j.len(), 1, "one T junction: {j:?}");
    let t = &j[0];
    assert_eq!(t["major"], json!("A"));
    assert_eq!(t["minor"], json!("B"));
    assert_eq!(t["end"], json!("end"), "B's end lies on A's body");
    assert_eq!(t["id"], json!("A|B|end"));
    near(at(t, "staMajor"), 40.0, 1e-6, "the major's station");
    near(at(t, "angle"), std::f64::consts::FRAC_PI_2, 1e-6, "a square T");
    near(at(&t["at"], "x"), 40.0, 1e-6, "at x");
    near(at(&t["at"], "y"), -16.0, 1e-4, "at the body edge");
    assert_eq!(t["openings"][0]["side"], json!("R"), "the side B comes from");
    near(at(&t["openings"][0], "from"), 28.0, 1e-6, "mouth before");
    near(at(&t["openings"][0], "to"), 52.0, 1e-6, "mouth after");
    near(at(&t["cl"], "staMajor"), 40.0, 1e-6, "the centreline tangents cross at A's 40");
    near(at(&t["cl"], "staMinor"), 60.0, 1e-4, "and B's 60");
    // roads on the same alignment are left alone
    let b2 = Road { al_id: "a1".into(), ..b.clone() };
    assert!(find_junctions(&[a.clone(), b2], "ft").is_empty(), "same alignment: no junction");
    // a crossing: B passes through A's middle
    let c = road("C", "a3", (40.0, -50.0), (40.0, 50.0), 0.0, 100.0);
    let j2 = find_junctions(&[a.clone(), c], "ft");
    assert_eq!(j2.len(), 1);
    let x = &j2[0];
    assert_eq!(x["end"], Value::Null, "a crossing, not an end");
    assert_eq!(x["id"], json!("A|C|x"));
    near(at(x, "staMajor"), 40.0, 1e-6, "A's station");
    near(at(x, "staMinor"), 50.0, 1e-6, "C's station");
    assert_eq!(x["openings"].as_array().unwrap().len(), 2, "both sides of A open");
    near(at(&x["mouth"]["minor"], "before"), 38.0, 1e-6, "the minor mouth before");
    near(at(&x["mouth"]["minor"], "after"), 62.0, 1e-6, "and after");
}

#[test]
fn the_pad_ends_and_the_body_and_elevations() {
    let a = road("A", "a1", (0.0, 0.0), (100.0, 0.0), 0.0, 100.0);
    let pads = json!([{ "id": "p1", "pts": [{ "x": -10, "y": -10 }, { "x": 10, "y": -10 }, { "x": 10, "y": 10 }, { "x": -10, "y": 10 }] }]);
    let e = pad_ends(&a, &pads, "ft");
    assert_eq!(e, vec![json!({ "pad": "p1", "end": "start" })], "the start lies in the pad");
    let far = road("F", "a9", (200.0, 0.0), (300.0, 0.0), 0.0, 100.0);
    assert!(pad_ends(&far, &pads, "ft").is_empty(), "a road far from the pad has no pad ends");
    // a built corridor's body (already-built sections as the corridor's info): two sections, 3 points a side
    let p = |x: f64, y: f64, z: f64| json!({ "x": x, "y": y, "z": z });
    let sec = |sta: f64| {
        json!({ "sta": sta,
        "L": [p(sta, 0.0, 10.0), p(sta, 12.0, 9.8), p(sta, 30.0, 5.0)],
        "R": [p(sta, 0.0, 10.0), p(sta, -12.0, 9.8), p(sta, -30.0, 5.0)] })
    };
    let info = json!({ "sections": [sec(0.0), sec(100.0)] });
    let body = body_of(&info).expect("body");
    assert_eq!(body["poly"].as_array().unwrap().len(), 4, "two points a side, the daylight left out");
    assert_eq!(body["lines"].as_array().unwrap().len(), 5, "centreline, two EOPs, two body edges");
    // the pad elevation: flat, and the mean value of the corners
    let flat =
        pad_z_at(&json!({ "z": 5.0, "pts": [{ "x": -10, "y": -10 }, { "x": 10, "y": -10 }, { "x": 10, "y": 10 }, { "x": -10, "y": 10 }] }));
    assert_eq!(flat(0.0, 0.0), Some(5.0));
    assert_eq!(flat(10.0, 0.0), Some(5.0), "on the edge counts");
    assert_eq!(flat(20.0, 0.0), None, "outside");
    let corners = pad_z_at(
        &json!({ "z": 0.0, "pts": [{ "x": -10, "y": -10, "z": 10 }, { "x": 10, "y": -10, "z": 11 }, { "x": 10, "y": 10, "z": 12 }, { "x": -10, "y": 10, "z": 13 }] }),
    );
    assert!((corners(0.0, 0.0).unwrap() - 11.5).abs() < 1e-6, "the mean of the four corners at the centre");
    // the built corridor's body elevation: the centre is the profile, off the body is null
    let z = road_z_at(&info, &a.al);
    assert!((z(50.0, 0.0).unwrap() - 10.0).abs() < 1e-6, "the centreline at the profile elevation");
    assert!(z(50.0, 40.0).is_none(), "off the body");
}
