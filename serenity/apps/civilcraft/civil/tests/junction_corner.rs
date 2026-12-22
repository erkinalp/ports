//! junction-corner.js: the return radius / turn defaults, the untrusted returns and turns, the corner area, the junction
//! corners with their fillets and problems, laneZ, the corner patch, widthAt and the turn widenings.

use cc_civil::alignment::{Alignment, Pi, build_alignment};
use cc_civil::junction::{find_junctions, nominal_widths};
use cc_civil::junction_corner::*;
use serde_json::{Value, json};

fn al(a: (f64, f64), b: (f64, f64)) -> Alignment {
    build_alignment(&[Pi { x: a.0, y: a.1, r: 0.0, ..Default::default() }, Pi { x: b.0, y: b.1, r: 0.0, ..Default::default() }], 0.0)
}
fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b} (±{tol})");
}
fn at(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(f64::NAN)
}
fn road(key: &str, al_id: &str, a: (f64, f64), b: (f64, f64), from: f64, to: f64) -> cc_civil::junction::Road {
    let w = nominal_widths(&json!({ "lane": 12.0, "shoulder": 4.0 }), "ft");
    cc_civil::junction::Road { key: key.into(), al_id: al_id.into(), al: al(a, b), from, to, w }
}

#[test]
fn the_defaults_and_the_untrusted_returns_and_turns() {
    let plan = json!([{ "centre": { "x": 0, "y": 0 }, "radius": 12 }, { "centre": { "x": 100, "y": 100 }, "radius": 20 }]);
    assert_eq!(
        default_radius("ft", &plan, Some(cc_civil::junction::P { x: 1.0, y: 1.0 }), 0.0),
        12.0,
        "the plan intersection within the tolerance"
    );
    assert_eq!(default_radius("ft", &plan, Some(cc_civil::junction::P { x: -90.0, y: 0.0 }), 0.0), 30.0, "nothing near: the ft default");
    assert_eq!(default_radius("m", &json!([]), None, 0.0), 9.0);
    let td = turn_defaults("ft");
    assert_eq!((at(&td, "w"), at(&td, "taper"), at(&td, "storage")), (11.0, 100.0, 100.0));
    let tm = turn_defaults("m");
    assert_eq!((at(&tm, "w"), at(&tm, "taper"), at(&tm, "storage")), (3.3, 30.0, 30.0));
    let r = clean_returns(Some(
        &json!({ "A|B|end": { "r": 40, "c": { "bb": 20, "bf": 600, "zz": 5 } }, "bad": { "r": 5 }, "A|B|x#2": { "r": 0 }, "a|b|mid": { "r": 5 } }),
    ));
    let r = r.expect("valid returns");
    assert_eq!(r["A|B|end"]["r"], json!(40.0));
    assert_eq!(r["A|B|end"]["c"], json!({ "bb": 20.0 }), "a corner radius over 500 / a bad corner key dropped");
    assert_eq!(r["A|B|x#2"]["r"], json!(0.0));
    assert!(r.get("bad").is_none(), "a key without the three parts is dropped");
    assert!(r.get("a|b|mid").is_none(), "the end part must be start / end / x");
    let t = clean_turns(
        Some(&json!([
            { "j": "A|B|end", "approach": "before", "turn": "left", "w": 1000, "taper": -5, "storage": 50 },
            { "j": "A|B|end", "approach": "before", "turn": "right" },
            { "j": "A|B|end", "approach": "sideways", "turn": "left" }
        ])),
        "ft",
    );
    assert_eq!(t.len(), 1, "one per junction + approach, bad approaches dropped");
    assert_eq!((at(&t[0], "w"), at(&t[0], "taper"), at(&t[0], "storage")), (11.0, 100.0, 50.0), "out-of-range values take the defaults");
}

#[test]
fn the_corner_area_and_the_junction_corners() {
    near(corner_area(std::f64::consts::FRAC_PI_2, 9.0), 81.0 * (1.0 - std::f64::consts::PI / 4.0), 1e-9, "a right-angle corner's area");
    let a = road("A", "a1", (0.0, 0.0), (100.0, 0.0), 0.0, 100.0);
    let b = road("B", "a2", (40.0, -60.0), (40.0, 0.0), 0.0, 60.0);
    let j = find_junctions(&[a.clone(), b.clone()], "ft");
    let c = junction_corners(&j[0], &a, &b, 9.0, None, None);
    let corners = c["corners"].as_array().unwrap();
    assert_eq!(corners.len(), 2, "a T has two returns: the two sides of the through road");
    assert!(c["problems"].as_array().is_some_and(Vec::is_empty), "no problems: {}", c["problems"]);
    let keys: Vec<&str> = corners.iter().filter_map(|k| k["key"].as_str()).collect();
    assert_eq!(keys, vec!["bf", "bb"], "the forward and backward legs of the major road");
    for k in corners {
        assert_eq!(k["kind"], json!("right"));
        near(at(k, "radius"), 9.0, 1e-9, "the requested radius");
        near(at(k, "area"), 81.0 * (1.0 - std::f64::consts::PI / 4.0), 1e-6, "the corner area by hand");
        near(at(k, "length"), 9.0 * std::f64::consts::FRAC_PI_2, 1e-9, "the arc length");
        assert!(k["arc"].as_array().unwrap().len() >= 3, "the fillet arc");
    }
    // a skewed junction under 45° gets no returns and says so
    let skew = json!({ "angle": 0.4, "end": "end", "staMajor": 40.0, "staMinor": 60.0 });
    let c2 = junction_corners(&skew, &a, &b, 30.0, None, None);
    assert_eq!(c2["problems"][0]["code"], json!("angle"));
    assert!(c2["corners"].as_array().unwrap().is_empty());
    // a radius too long for the legs is shortened
    let c3 = junction_corners(&j[0], &a, &b, 1000.0, None, None);
    assert!(c3["problems"].as_array().unwrap().iter().any(|p| p["code"] == json!("radius.long")));
    assert!(c3["corners"].as_array().unwrap().iter().any(|k| k["clamped"] == json!(true)));
}

#[test]
fn the_lane_plane_and_the_corner_patch() {
    let p = |x: f64, y: f64, z: f64| json!({ "x": x, "y": y, "z": z });
    let sec = |sta: f64| json!({ "sta": sta, "L": [p(sta, 0.0, 10.0), p(sta, 12.0, 9.8)], "R": [p(sta, 0.0, 10.0), p(sta, -12.0, 9.8)] });
    let info = json!({ "sections": [sec(0.0), sec(100.0)] });
    let a = al((0.0, 0.0), (100.0, 0.0));
    let z = lane_z(&info, &a);
    near(z(50.0, 6.0).unwrap(), 10.0 - 6.0 * (0.2 / 12.0), 1e-9, "the lane plane at 6 right of the centre");
    near(z(50.0, 30.0).unwrap(), 10.0 - 30.0 * (0.2 / 12.0), 1e-9, "extended outward past the edge");
    assert!(z(-5.0, 0.0).is_none(), "off the corridor's stations");
    // the corner patch of the T's first corner
    let b = road("B", "a2", (40.0, -60.0), (40.0, 0.0), 0.0, 60.0);
    let j = find_junctions(&[road("A", "a1", (0.0, 0.0), (100.0, 0.0), 0.0, 100.0), b.clone()], "ft");
    let a = road("A", "a1", (0.0, 0.0), (100.0, 0.0), 0.0, 100.0);
    let c = junction_corners(&j[0], &a, &b, 30.0, None, None);
    let corner = &c["corners"][0];
    let za = lane_z(&info, &a.al);
    let zb = lane_z(&info, &b.al);
    let piece = corner_piece(corner, &zb, &za, 0.0, 0.03).expect("the corner patch");
    assert_eq!(piece["breaklines"].as_array().unwrap().len(), 3, "the return, and its two edges");
    let bl = piece["breaklines"].as_array().unwrap();
    assert_eq!(
        piece["poly"].as_array().unwrap().len(),
        bl[1]["pts"].as_array().unwrap().len() + bl[2]["pts"].as_array().unwrap().len() + corner["arc"].as_array().unwrap().len() - 3,
        "E1 + the arc without its ends + E2 without C"
    );
    assert!(!piece["region"].as_array().unwrap().is_empty());
    assert!(!piece["points"].as_array().unwrap().is_empty(), "the mean value grid inside");
    assert_eq!(piece["fan"].as_array().unwrap().len(), corner["arc"].as_array().unwrap().len() - 1, "a fan from C");
}

#[test]
fn the_width_and_the_turn_widenings() {
    let knots = json!([[28, 0], [52, 11], [152, 11], [252, 0]]);
    near(width_at(&knots, 40.0), 5.5, 1e-9, "linear in the taper");
    near(width_at(&knots, 100.0), 11.0, 1e-9, "full width in the storage");
    near(width_at(&knots, 202.0), 5.5, 1e-9, "back down across the mouth");
    assert_eq!(width_at(&knots, 300.0), 0.0, "nothing past the last knot");
    let a = road("A", "a1", (0.0, 0.0), (100.0, 0.0), 0.0, 100.0);
    let b = road("B", "a2", (40.0, -60.0), (40.0, 0.0), 0.0, 60.0);
    let j = find_junctions(&[a.clone(), b.clone()], "ft");
    let corridor = json!({ "turns": [{ "j": "A|B|end", "approach": "after", "turn": "right", "w": 11, "taper": 100, "storage": 100 }] });
    let w = turn_widenings(&corridor, &Value::Array(j.clone()), "A", "ft", 0.0, 300.0);
    assert_eq!(w.len(), 1, "the turn lane on the major road");
    assert_eq!(w[0]["side"], json!("L"), "an after approach turning right widens the alignment's left");
    assert_eq!(w[0]["knots"], json!([[28.0, 0.0], [52.0, 11.0], [152.0, 11.0], [252.0, 0.0]]));
    assert_eq!((at(&w[0], "mouth"), at(&w[0], "from"), at(&w[0], "to")), (52.0, 28.0, 252.0));
    assert!(w[0]["problems"].as_array().unwrap().is_empty());
    let short = turn_widenings(&corridor, &Value::Array(j.clone()), "A", "ft", 0.0, 100.0);
    assert_eq!(short[0]["problems"][0]["code"], json!("turn.short"), "a taper beyond the corridor's range is flagged");
    assert!(turn_widenings(&corridor, &Value::Array(j), "B", "ft", 0.0, 300.0).is_empty(), "the minor side has no after mouth here");
}
