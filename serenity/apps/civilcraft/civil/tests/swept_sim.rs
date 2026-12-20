//! swept.js's simulation and body outline against the Node oracle: a straight run (frames, wheel and corner paths), the
//! tractor-semitrailer's 90° turn, a tight reverse turn that breaks the lock and the articulation limit, a reversing
//! hitch ahead of the axle, the short-path answer and the body corners.

use cc_civil::project::js_stringify;
use cc_civil::swept::{body_outline, clean_vehicle, simulate, vehicles};
use serde_json::{Value, json};

fn ft_vehicle(key: &str) -> Value {
    let vs = vehicles("ft");
    let v = vs.as_array().unwrap().iter().find(|v| v["key"] == json!(key)).cloned().unwrap();
    clean_vehicle(Some(&v), "ft")
}
fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!(a.is_finite() && (a - b).abs() <= tol, "{m}: {a} vs {b}");
}
fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

#[test]
fn the_straight_run_follows_the_node_oracle() {
    let car = ft_vehicle("car");
    let s = simulate(&car, Some(&json!([{ "x": 0, "y": 0 }, { "x": 100, "y": 0 }])), "forward", None);
    assert_eq!(s["frames"].as_array().map(Vec::len), Some(365));
    same(&s["frames"][0], &json!({ "s": 0.0, "units": [{ "x": -11.0, "y": 0.0, "th": 0.0 }], "steer": 0.0, "art": [] }), "the first frame");
    same(
        &s["frames"][364],
        &json!({ "s": 100.0, "units": [{ "x": 89.0, "y": 0.0, "th": 0.0 }], "steer": 0.0, "art": [] }),
        "the last frame",
    );
    near(s["frames"][1]["s"].as_f64().unwrap(), 0.27472527472527475, 1e-12, "the step");
    near(s["frames"][1]["units"][0]["x"].as_f64().unwrap(), -10.725274725274724, 1e-9, "the second frame's rear axle");
    assert_eq!(s["maxSteer"], json!(0.0));
    assert_eq!(s["maxArt"], json!([]));
    assert_eq!(s["problems"], json!([]));
    assert_eq!(s["length"], json!(100.0));
    assert_eq!(s["mode"], json!("forward"));
    // the wheel paths: the tractor's front and rear axles, both sides (4 paths); the corners: 4
    assert_eq!(s["wheels"].as_array().map(Vec::len), Some(4));
    assert_eq!(s["corners"].as_array().map(Vec::len), Some(4));
    for w in s["wheels"].as_array().unwrap() {
        assert_eq!(w.as_array().map(Vec::len), Some(365), "one point per frame");
    }
    same(&s["wheels"][0][0], &json!({ "x": -11.0, "y": -3.0 }), "the rear left wheel's start");
    same(&s["wheels"][0][364], &json!({ "x": 89.0, "y": -3.0 }), "the rear left wheel's end");
    same(&s["wheels"][1][0], &json!({ "x": -11.0, "y": 3.0 }), "the rear right wheel's start");
    same(&s["wheels"][3][364], &json!({ "x": 100.0, "y": 3.0 }), "the front right wheel's end");
    same(&s["corners"][0][0], &json!({ "x": -16.0, "y": -3.5 }), "rear right corner at the start");
    same(&s["corners"][0][364], &json!({ "x": 84.0, "y": -3.5 }), "rear right corner at the end");
    same(&s["corners"][3][0], &json!({ "x": -16.0, "y": 3.5 }), "front left corner at the start");
    same(&s["corners"][3][364], &json!({ "x": 84.0, "y": 3.5 }), "front left corner at the end");
}

#[test]
fn the_semitrailer_turn_follows_the_node_oracle() {
    let semi = ft_vehicle("semi");
    let path = json!([
        { "x": 0, "y": 0 }, { "x": 0, "y": 100, "b": (std::f64::consts::PI / 8.0).tan() },
        { "x": -50, "y": 150 }, { "x": -200, "y": 150 }
    ]);
    let s = simulate(&semi, Some(&path), "forward", None);
    assert_eq!(s["frames"].as_array().map(Vec::len), Some(694));
    near(s["length"].as_f64().unwrap(), 328.53981633974485, 1e-9, "the path length (the arc included)");
    let first = &s["frames"][0]["units"];
    near(first[0]["x"].as_f64().unwrap(), 0.0, 1e-9, "the tractor starts straight behind");
    near(first[0]["y"].as_f64().unwrap(), -19.0, 1e-9, "the tractor's rear axle");
    near(first[0]["th"].as_f64().unwrap(), 1.5707963267948966, 1e-12, "heading north");
    near(first[1]["y"].as_f64().unwrap(), -60.0, 1e-9, "the trailer's rear axle 41 ft behind the hitch");
    assert_eq!(s["frames"][0]["art"], json!([0.0]));
    let last = &s["frames"][693]["units"];
    near(last[0]["x"].as_f64().unwrap(), -181.00000019715765, 1e-6, "the tractor's end x");
    near(last[0]["y"].as_f64().unwrap(), 149.997262849911, 1e-6, "the tractor's end y");
    near(last[0]["th"].as_f64().unwrap(), 3.1414485930582954, 1e-6, "the tractor's end heading");
    near(last[1]["x"].as_f64().unwrap(), -140.028239029913, 1e-6, "the trailer's end x");
    near(last[1]["y"].as_f64().unwrap(), 148.47582049008807, 1e-6, "the trailer's end y");
    near(last[1]["th"].as_f64().unwrap(), 3.1044757815186825, 1e-6, "the trailer's end heading");
    near(s["frames"][693]["steer"].as_f64().unwrap(), 0.008358031509274924, 1e-9, "the end steering (degrees)");
    near(s["frames"][693]["art"][0].as_f64().unwrap(), 2.1183860579524034, 1e-9, "the end articulation (degrees)");
    near(s["maxSteer"].as_f64().unwrap(), 21.87064627190004, 1e-6, "the greatest steering");
    near(s["maxArt"][0].as_f64().unwrap(), 37.73742070733289, 1e-6, "the greatest articulation");
    assert_eq!(s["problems"], json!([]));
    assert_eq!(s["wheels"].as_array().map(Vec::len), Some(6), "tractor front and rear, trailer axle, both sides");
    assert_eq!(s["corners"].as_array().map(Vec::len), Some(8), "four corners per unit");
    assert_eq!(s["wheels"][0].as_array().map(Vec::len), Some(694));
    near(s["frames"][1]["s"].as_f64().unwrap(), 0.47393364928909953, 1e-12, "the step");
    // the body outline at a frame: the tractor and the trailer
    let f = &s["frames"][10];
    let b1 = body_outline(&semi, f, 1);
    near(b1[0]["x"].as_f64().unwrap(), 4.2499999999999964, 1e-9, "trailer corner 0 x");
    near(b1[0]["y"].as_f64().unwrap(), -63.260663507109, 1e-9, "trailer corner 0 y");
    near(b1[1]["y"].as_f64().unwrap(), -11.260663507109001, 1e-9, "trailer corner 1 y");
    near(b1[2]["x"].as_f64().unwrap(), -4.250000000000001, 1e-9, "trailer corner 2 x");
    near(b1[3]["y"].as_f64().unwrap(), -63.260663507109, 1e-9, "trailer corner 3 y");
    let b0 = body_outline(&semi, f, 0);
    near(b0[0]["x"].as_f64().unwrap(), 4.249999999999999, 1e-9, "tractor corner 0 x");
    near(b0[1]["y"].as_f64().unwrap(), 8.739336492890995, 1e-9, "tractor corner 1 y");
    near(b0[3]["x"].as_f64().unwrap(), -4.250000000000001, 1e-9, "tractor corner 3 x");
}

#[test]
fn the_tight_reverse_turn_breaks_the_limits() {
    let ct = ft_vehicle("cartrailer");
    let path = json!([
        { "x": 0, "y": 0 }, { "x": 0, "y": 30, "b": (std::f64::consts::PI / 4.0).tan() },
        { "x": -12, "y": 42 }, { "x": -12, "y": 60 }
    ]);
    let s = simulate(&ct, Some(&path), "reverse", None);
    assert_eq!(s["mode"], json!("reverse"));
    assert_eq!(s["frames"].as_array().map(Vec::len), Some(274));
    near(s["length"].as_f64().unwrap(), 74.6572976289502, 1e-9, "the length");
    let first = &s["frames"][0]["units"];
    near(first[0]["y"].as_f64().unwrap(), -17.0, 1e-9, "reversing: the units face against the travel direction");
    near(first[0]["th"].as_f64().unwrap(), 4.71238898038469, 1e-12, "the tractor's heading");
    near(first[1]["y"].as_f64().unwrap(), 0.0, 1e-9, "the last axle sits on the path's start");
    let last = &s["frames"][273]["units"];
    near(last[0]["x"].as_f64().unwrap(), -10.687824158613504, 1e-6, "the car's rear axle x");
    near(last[0]["y"].as_f64().unwrap(), 43.17525186550825, 1e-6, "the car's rear axle y");
    near(last[0]["th"].as_f64().unwrap(), -1.305251364478074, 1e-6, "the car's heading");
    near(last[1]["th"].as_f64().unwrap(), 4.71238898038469, 1e-9, "the trailer's heading");
    near(s["frames"][273]["steer"].as_f64().unwrap(), 31.61562809961403, 1e-6, "the end steering");
    near(s["frames"][273]["art"][0].as_f64().unwrap(), 15.214605611714388, 1e-6, "the end articulation");
    near(s["maxSteer"].as_f64().unwrap(), 89.4190817603373, 1e-6, "the greatest steering");
    near(s["maxArt"][0].as_f64().unwrap(), 155.61705401336744, 1e-6, "the greatest articulation");
    // the lock and the articulation limit are each said once, at the station where they are first exceeded
    let ps = s["problems"].as_array().unwrap();
    assert_eq!(ps.len(), 2);
    assert_eq!(ps[0]["kind"], json!("steer"));
    near(ps[0]["s"].as_f64().unwrap(), 30.274817501329384, 1e-9, "steer s");
    near(ps[0]["value"].as_f64().unwrap(), 56.65116949925746, 1e-6, "steer value");
    assert_eq!(ps[0]["limit"], json!(35.0));
    assert_eq!(ps[1]["kind"], json!("articulation"));
    assert_eq!(ps[1]["unit"], json!(1));
    near(ps[1]["s"].as_f64().unwrap(), 30.274817501329384, 1e-9, "articulation s");
    near(ps[1]["value"].as_f64().unwrap(), 96.76995043460315, 1e-6, "articulation value");
    assert_eq!(ps[1]["limit"], json!(80.0));
    assert_eq!(s["wheels"].as_array().map(Vec::len), Some(6));
    assert_eq!(s["corners"].as_array().map(Vec::len), Some(8));
}

#[test]
fn the_hitch_ahead_of_the_axle_and_the_short_path() {
    // a trailer hitched ahead of the axle (c < 0), reversing: taken as on it, and said once
    let mut semi = ft_vehicle("semi");
    semi["trailers"][0]["hitch"] = json!(-1.0);
    let s = simulate(&semi, Some(&json!([{ "x": 0, "y": 0 }, { "x": 0, "y": 50 }])), "reverse", None);
    assert_eq!(s["frames"].as_array().map(Vec::len), Some(107));
    let ps = s["problems"].as_array().unwrap();
    assert_eq!(ps.len(), 1);
    assert_eq!(ps[0]["kind"], json!("hitch"));
    assert_eq!(ps[0]["unit"], json!(1));
    near(ps[0]["s"].as_f64().unwrap(), 0.4716981132075472, 1e-12, "hitch s");
    assert_eq!(ps[0]["value"], json!(-1.0));
    assert_eq!(ps[0]["limit"], json!(0.0));
    let last = &s["frames"][106]["units"];
    near(last[0]["y"].as_f64().unwrap(), 9.0, 1e-9, "the tractor's rear axle");
    near(last[0]["th"].as_f64().unwrap(), -1.5707963267948966, 1e-12, "the tractor's heading");
    near(last[1]["y"].as_f64().unwrap(), 50.0, 1e-9, "the trailer's axle on the path");
    assert_eq!(s["maxSteer"], json!(0.0));
    assert_eq!(s["maxArt"], json!([0.0]));
    // no segment (one point, or none): the short answer with the problem
    let car = ft_vehicle("car");
    same(
        &simulate(&car, Some(&json!([{ "x": 0, "y": 0 }])), "forward", None),
        &json!({ "frames": [], "wheels": [], "corners": [], "maxSteer": 0.0, "maxArt": [], "problems": [{ "kind": "short", "s": 0.0, "value": 0.0, "limit": 0.0 }], "length": 0.0, "mode": "forward" }),
        "one point",
    );
    same(
        &simulate(&car, Some(&json!([])), "reverse", None),
        &json!({ "frames": [], "wheels": [], "corners": [], "maxSteer": 0.0, "maxArt": [], "problems": [{ "kind": "short", "s": 0.0, "value": 0.0, "limit": 0.0 }], "length": 0.0, "mode": "reverse" }),
        "no points",
    );
}
