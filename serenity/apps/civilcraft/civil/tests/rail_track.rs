//! rail.js (C10): the track's cross section (`trackShape`), the corridor quantities (`trackQuantities`) and the plan
//! items (`railSceneItems`) — against the reference JS.

use cc_civil::project::js_stringify;
use cc_civil::rail::{rail_defaults, rail_scene_items, track_quantities, track_shape};
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn secs(shape_a: &Value, shape_b: &Value, len: f64) -> Value {
    json!([
        { "sta": 0, "track": { "shape": shape_a, "p": { "x": 0, "y": 0 }, "r": { "x": 1, "y": 0 } } },
        { "sta": len, "track": { "shape": shape_b, "p": { "x": len, "y": 0 }, "r": { "x": 1, "y": 0 } } }
    ])
}

#[test]
fn the_track_shape_quantities_and_scene_items() {
    let d = rail_defaults("m");
    // ---- trackShape: the single track, two tracks with 80 mm cant, three tracks with -60 mm cant and another section, ft
    let s1 = track_shape(&d, 0.0, 0.0, "m");
    same(&s1["tracks"][0]["rails"], &json!([{ "o": -0.7535, "z": 0 }, { "o": 0.7535, "z": 0 }]), "s1 rails");
    assert_eq!(s1["tracks"].as_array().map(|a| a.len()), Some(1));
    assert_eq!(s1["tracks"][0]["slope"].as_f64(), Some(0.0));
    assert_eq!(s1["tracks"][0]["below"].as_f64(), Some(0.182));
    same(
        &s1["tracks"][0]["sleeper"],
        &json!([{ "o": -1.3, "z": -0.182 }, { "o": 1.3, "z": -0.182 }, { "o": 1.3, "z": -0.402 }, { "o": -1.3, "z": -0.402 }]),
        "s1 sleeper",
    );
    assert_eq!(s1["z0"].as_f64(), Some(-0.679395));
    assert_eq!(s1["areas"]["ballast"].as_f64(), Some(2.0979373078926704));
    assert_eq!(s1["areas"]["sub"].as_f64(), Some(1.2456931937172775));
    same(
        &s1["top"]["L"],
        &json!([
            { "o": 0, "z": -0.212, "code": "CL" }, { "o": -1.3, "z": -0.212, "code": "SLP" },
            { "o": -1.7000000000000002, "z": -0.212, "code": "BSH" },
            { "o": -2.5142329842931943, "z": -0.7548219895287958, "code": "BTOE" },
            { "o": -3.1142329842931944, "z": -0.7728219895287958, "code": "CESS" }
        ]),
        "s1 top L",
    );
    same(
        &s1["ballast"],
        &json!([
            { "o": -2.5142329842931943, "z": -0.7548219895287958 }, { "o": -1.7000000000000002, "z": -0.212 },
            { "o": -1.3, "z": -0.212 }, { "o": 0, "z": -0.212 }, { "o": 1.3, "z": -0.212 },
            { "o": 1.7000000000000002, "z": -0.212 }, { "o": 2.5142329842931943, "z": -0.7548219895287958 }, { "o": 0, "z": -0.679395 }
        ]),
        "s1 ballast",
    );
    same(
        &s1["sub"],
        &json!([
            { "o": -3.1142329842931944, "z": -0.7728219895287958 }, { "o": 0, "z": -0.679395 },
            { "o": 3.1142329842931944, "z": -0.7728219895287958 }, { "o": 3.1142329842931944, "z": -0.9728219895287957 },
            { "o": 0, "z": -0.8793949999999999 }, { "o": -3.1142329842931944, "z": -0.9728219895287957 }
        ]),
        "s1 sub",
    );
    // two tracks with 80 mm cant: the slope across the track, the second sleeper, the name SLP2
    let mut d2 = d.clone();
    d2["tracks"] = json!(2);
    let s2 = track_shape(&d2, 0.0, 80.0, "m");
    assert_eq!(s2["tracks"].as_array().map(|a| a.len()), Some(2));
    assert_eq!(s2["tracks"][0]["c"].as_f64(), Some(-2.0));
    assert_eq!(s2["tracks"][1]["c"].as_f64(), Some(2.0));
    assert_eq!(s2["tracks"][0]["slope"].as_f64(), Some(0.05308560053085601));
    same(&s2["tracks"][0]["rails"], &json!([{ "o": -2.7535, "z": 0 }, { "o": -1.2465000000000002, "z": 0.08 }]), "s2 left track rails");
    same(&s2["tracks"][1]["rails"], &json!([{ "o": 1.2465000000000002, "z": 0 }, { "o": 2.7535, "z": 0.08 }]), "s2 right track rails");
    same(
        &s2["top"]["L"],
        &json!([
            { "o": 0, "z": -0.172, "code": "CL" }, { "o": -0.7, "z": -0.10298871930988719, "code": "SLP" },
            { "o": -3.3, "z": -0.2410112806901128, "code": "SLP2" }, { "o": -3.6999999999999997, "z": -0.2410112806901128, "code": "BSH" },
            { "o": -4.539675998916053, "z": -0.8007952799674816, "code": "BTOE" }, { "o": -5.1396759989160525, "z": -0.8187952799674816, "code": "CESS" }
        ]),
        "s2 top L: SLP, SLP2, BSH, BTOE, CESS",
    );
    assert_eq!(s2["areas"]["ballast"].as_f64(), Some(4.635717658985585));
    assert_eq!(s2["areas"]["sub"].as_f64(), Some(2.0992282722513096));
    assert_eq!(s2["z0"].as_f64(), Some(-0.664605));
    // three tracks, a negative cant, the 115RE section and a 12 mm pad
    let mut d3 = d.clone();
    d3["tracks"] = json!(3);
    d3["centres"] = json!(5);
    d3["rail"] = json!("115RE");
    d3["pad"] = json!(12);
    let s3 = track_shape(&d3, 60.0, 0.0, "m");
    assert_eq!(s3["tracks"].as_array().map(|a| a.len()), Some(3));
    assert_eq!(s3["tracks"][0]["c"].as_f64(), Some(-5.0));
    assert_eq!(s3["tracks"][0]["below"].as_f64(), Some(0.18030000000000002));
    same(
        &s3["tracks"][0]["rails"],
        &json!([{ "o": -5.75205, "z": 0.06 }, { "o": -4.24795, "z": 0 }]),
        "s3 rails of track 0 (left rail higher)",
    );
    assert_eq!(s3["top"]["L"].as_array().map(|a| a.len()), Some(7), "CL, SLP, SLP2, SLP3, BSH, BTOE, CESS");
    assert_eq!(s3["top"]["L"][3]["code"], json!("SLP3"));
    assert_eq!(s3["areas"]["ballast"].as_f64(), Some(8.782803570368243));
    assert_eq!(s3["areas"]["sub"].as_f64(), Some(3.358809528795811));
    assert_eq!(s3["z0"].as_f64(), Some(-0.6777384999999999));
    // the ft default rail with 152 mm cant: US survey foot lengths
    let df = rail_defaults("ft");
    let s4 = track_shape(&df, 0.0, 152.0, "ft");
    assert_eq!(s4["tracks"][0]["below"].as_f64(), Some(0.5849725833333335));
    assert_eq!(s4["tracks"][0]["slope"].as_f64(), Some(0.10105711056445714));
    same(
        &s4["tracks"][0]["rails"],
        &json!([{ "o": -2.4673507083333335, "z": 0 }, { "o": 2.4673507083333335, "z": 0.49868666666666667 }]),
        "s4 rails",
    );
    assert_eq!(s4["areas"]["ballast"].as_f64(), Some(23.707866330008635));
    assert_eq!(s4["areas"]["sub"].as_f64(), Some(10.102077715314138));
    // ---- trackQuantities
    let q1 = track_quantities(Some(&secs(&s1, &s1, 100.0)), Some(&d), "m");
    same(
        &q1,
        &json!({ "length": 100, "tracks": [{ "c": 0, "length": 100, "sleepers": 167, "rail": 200 }], "sleepers": 167, "railLength": 200, "sleeperVolume": 26.746720000000003, "ballastGross": 209.79373078926704, "ballast": 186.69429078926703, "sub": 124.56931937172774 }),
        "q1: one track, straight",
    );
    let q2 = track_quantities(Some(&secs(&s2, &s2, 200.0)), Some(&d2), "m");
    same(
        &q2,
        &json!({ "length": 200, "tracks": [{ "c": -2, "length": 200, "sleepers": 334, "rail": 400 }, { "c": 2, "length": 200, "sleepers": 334, "rail": 400 }], "sleepers": 668, "railLength": 800, "sleeperVolume": 106.98688000000001, "ballastGross": 927.143531797117, "ballast": 834.745771797117, "sub": 419.8456544502619 }),
        "q2: two tracks",
    );
    let q3 = track_quantities(
        Some(&json!([
            { "sta": 0, "track": { "shape": s2, "p": { "x": 0, "y": 0 }, "r": { "x": 0, "y": 1 } } },
            { "sta": 50, "track": { "shape": s2, "p": { "x": -50, "y": 100 }, "r": { "x": 0, "y": 1 } } }
        ])),
        Some(&d2),
        "m",
    );
    same(
        &q3,
        &json!({ "length": 50, "tracks": [{ "c": -2, "length": 111.80339887498948, "sleepers": 187, "rail": 223.60679774997897 }, { "c": 2, "length": 111.80339887498948, "sleepers": 187, "rail": 223.60679774997897 }], "sleepers": 374, "railLength": 447.21359549995793, "sleeperVolume": 59.89984, "ballastGross": 231.78588294927926, "ballast": 180.05420294927927, "sub": 104.96141361256548 }),
        "q3: the sections' track centres moved, so the length exceeds the stations' span",
    );
    let empty =
        json!({ "length": 0, "tracks": [], "sleepers": 0, "railLength": 0, "sleeperVolume": 0, "ballastGross": 0, "ballast": 0, "sub": 0 });
    same(
        &track_quantities(
            Some(&json!([{ "sta": 0, "track": { "shape": s1, "p": { "x": 0, "y": 0 }, "r": { "x": 1, "y": 0 } } }])),
            Some(&d),
            "m",
        ),
        &empty,
        "q4: one section only",
    );
    same(&track_quantities(None, Some(&d), "m"), &empty, "q5: no sections");
    // ---- railSceneItems
    let sc1 = rail_scene_items(Some(&json!([{ "sections": secs(&s1, &s1, 100.0) }, { "sections": secs(&s2, &s2, 100.0) }])));
    same(
        &sc1,
        &json!([
            { "layer": "C-RAIL-TRAK", "kind": "poly", "pts": [{ "x": -0.7535, "y": 0 }, { "x": 99.2465, "y": 0 }] },
            { "layer": "C-RAIL-TRAK", "kind": "poly", "pts": [{ "x": 0.7535, "y": 0 }, { "x": 100.7535, "y": 0 }] },
            { "layer": "C-RAIL-TRAK", "kind": "poly", "pts": [{ "x": -2.7535, "y": 0 }, { "x": 97.2465, "y": 0 }] },
            { "layer": "C-RAIL-TRAK", "kind": "poly", "pts": [{ "x": -1.2465000000000002, "y": 0 }, { "x": 98.7535, "y": 0 }] },
            { "layer": "C-RAIL-CNTR", "kind": "poly", "dashed": true, "pts": [{ "x": -2, "y": 0 }, { "x": 98, "y": 0 }] },
            { "layer": "C-RAIL-TRAK", "kind": "poly", "pts": [{ "x": 1.2465000000000002, "y": 0 }, { "x": 101.2465, "y": 0 }] },
            { "layer": "C-RAIL-TRAK", "kind": "poly", "pts": [{ "x": 2.7535, "y": 0 }, { "x": 102.7535, "y": 0 }] },
            { "layer": "C-RAIL-CNTR", "kind": "poly", "dashed": true, "pts": [{ "x": 2, "y": 0 }, { "x": 102, "y": 0 }] }
        ]),
        "sc1: the rails and the centres of the two items",
    );
    // one-section items and non-items are skipped
    same(
        &rail_scene_items(Some(&json!([{ "sections": secs(&s1, &s1, 100.0).as_array().unwrap()[..1].to_vec() }, {}]))),
        &json!([]),
        "sc2: no item with two sections",
    );
    same(&rail_scene_items(None), &json!([]), "no items");
}
