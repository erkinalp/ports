//! rail.js / rail-standard.js / rail-clearance.js (C10 railway settings): the placeholders and their cleaning, the
//! gauges / profiles, the converters, the equilibrium cant, the cant ramp shapes, the cited standards and the
//! clearance envelope at one station — against the reference JS.

use cc_civil::project::js_stringify;
use cc_civil::rail::{
    MAX_TRACKS, base_of, cant_type, clean_rail, equilibrium_cant, gauges, kmh, mm_to, more_limits, pivots, rail_defaults, rail_profiles,
    ramp_peak, ramp_shape, shape_of, sleepers, to_m,
};
use cc_civil::rail_clearance::{clean_clearance, envelope_edges, envelope_on, outline_of, outlines};
use cc_civil::rail_standard::{CITE_KEYS, cite_of, clean_cites, clean_std, standards};
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn near(a: f64, b: f64, m: &str) {
    assert!((a - b).abs() <= 1e-12 * b.abs().max(1.0), "{m}: {a} vs {b}");
}

#[test]
fn the_rail_settings_standards_and_clearance_envelope() {
    // ---- railDefaults (ft and m), the Node oracle's objects
    same(
        &rail_defaults("ft"),
        &json!({
            "on": true, "gauge": 1435, "base": null, "tracks": 1, "centres": 14, "pivot": "low", "rail": "115RE", "pad": 10,
            "sleeper": { "material": "timber", "length": 8.5, "width": 0.75, "depth": 0.583, "spacing": 1.625 },
            "ballast": { "depth": 1, "shoulder": 1, "slope": 1.5, "crib": 0.1 },
            "sub": { "depth": 0.5, "cess": 2, "fall": 0.03 },
            "limits": { "cant": 152, "deficiency": 76, "excess": 76, "gradient": 2.1, "rate": 50, "grade": 10, "vRadius": 0.35, "vLength": 100, "radius": 0, "elementTime": 1.8, "defRate": 55 },
            "minSpeed": null, "std": "none", "cites": {}
        }),
        "railDefaults('ft')",
    );
    same(
        &rail_defaults("m"),
        &json!({
            "on": true, "gauge": 1435, "base": null, "tracks": 1, "centres": 4, "pivot": "low", "rail": "60E1", "pad": 10,
            "sleeper": { "material": "concrete", "length": 2.6, "width": 0.28, "depth": 0.22, "spacing": 0.6 },
            "ballast": { "depth": 0.3, "shoulder": 0.4, "slope": 1.5, "crib": 0.03 },
            "sub": { "depth": 0.2, "cess": 0.6, "fall": 0.03 },
            "limits": { "cant": 160, "deficiency": 130, "excess": 110, "gradient": 2.25, "rate": 55, "grade": 12.5, "vRadius": 0.35, "vLength": 20, "radius": 0, "elementTime": 1.8, "defRate": 55 },
            "minSpeed": null, "std": "none", "cites": {}
        }),
        "railDefaults('m')",
    );
    // ---- cleanRail: the kept values, the defaults for the out-of-range ones, the clearance and the cited standard
    let c1 = clean_rail(
        Some(&json!({
            "on": true, "gauge": 1434, "base": 1500, "tracks": 3, "centres": 5, "pivot": "inner", "rail": "60E1", "pad": 12,
            "sleeper": { "material": "steel", "length": 2.7 }, "limits": { "cant": 150, "grade": 11 },
            "std": "eu", "cites": { "cant": " EN 13803 5.2 ", "gauge": "   " }, "minSpeed": 80,
            "clearance": { "on": true, "outline": "box" }
        })),
        "m",
    );
    same(
        &c1,
        &json!({
            "on": true, "gauge": 1434, "base": 1500, "tracks": 3, "centres": 5, "pivot": "inner", "rail": "60E1", "pad": 12,
            "sleeper": { "material": "steel", "length": 2.7, "width": 0.28, "depth": 0.22, "spacing": 0.6 },
            "ballast": { "depth": 0.3, "shoulder": 0.4, "slope": 1.5, "crib": 0.03 },
            "sub": { "depth": 0.2, "cess": 0.6, "fall": 0.03 },
            "limits": { "cant": 150, "deficiency": 130, "excess": 110, "gradient": 2.25, "rate": 55, "grade": 11, "vRadius": 0.35, "vLength": 20, "radius": 0, "elementTime": 1.8, "defRate": 55 },
            "clearance": { "on": true, "outline": "box", "points": [], "length": 20, "bogie": 14, "step": 0, "platform": { "side": "", "offset": 1.75, "height": 0.76 } },
            "minSpeed": 80, "std": "eu", "cites": { "cant": "EN 13803 5.2" }
        }),
        "cleanRail of the kept values",
    );
    let long = "x".repeat(150);
    let c2 = clean_rail(
        Some(&json!({ "gauge": 10, "tracks": 9, "pivot": "x", "rail": "nope", "std": "zz", "cites": { "cant": 5, "gauge": long } })),
        "ft",
    );
    same(
        &c2,
        &json!({
            "on": false, "gauge": 1435, "base": null, "tracks": 1, "centres": 14, "pivot": "low", "rail": "115RE", "pad": 10,
            "sleeper": { "material": "timber", "length": 8.5, "width": 0.75, "depth": 0.583, "spacing": 1.625 },
            "ballast": { "depth": 1, "shoulder": 1, "slope": 1.5, "crib": 0.1 },
            "sub": { "depth": 0.5, "cess": 2, "fall": 0.03 },
            "limits": { "cant": 152, "deficiency": 76, "excess": 76, "gradient": 2.1, "rate": 50, "grade": 10, "vRadius": 0.35, "vLength": 100, "radius": 0, "elementTime": 1.8, "defRate": 55 },
            "minSpeed": null, "std": "none", "cites": { "gauge": "x".repeat(120) }
        }),
        "cleanRail of the bad values: defaults, the long clause cut to 120",
    );
    assert_eq!(clean_rail(None, "ft"), Value::Null);
    assert_eq!(clean_rail(Some(&json!("x")), "m"), Value::Null);
    // ---- baseOf / kmh / toM / mmTo
    near(base_of(Some(&json!({ "rail": "115RE" }))), 1504.1, "baseOf 115RE");
    near(base_of(Some(&json!({ "gauge": 1000 }))), 1072.0, "baseOf gauge 1000 + 72");
    near(base_of(Some(&json!({ "base": 1600 }))), 1600.0, "baseOf the set base");
    near(base_of(Some(&json!({ "rail": "60E1", "gauge": 1435 }))), 1507.0, "baseOf 60E1");
    same(
        &json!([
            kmh(Some(&json!(50)), "kmh"),
            kmh(Some(&json!(50)), "mph"),
            kmh(Some(&json!(-1)), "kmh"),
            kmh(Some(&json!(0)), "kmh"),
            kmh(Some(&Value::Null), "mph")
        ]),
        &json!([50, 80.4672, null, null, null]),
        "kmh",
    );
    let _ = json!(50);
    near(to_m(100.0, "m"), 100.0, "toM m");
    near(to_m(100.0, "ft"), 30.480060960121918, "toM ft");
    near(mm_to(1000.0, "m"), 1.0, "mmTo m");
    near(mm_to(1000.0, "ft"), 3.2808333333333337, "mmTo ft");
    // ---- equilibriumCant
    near(equilibrium_cant(100.0, 500.0, 1500.0), 235.96481292709632, "E(100, 500)");
    near(equilibrium_cant(100.0, 500.0, 1600.0), 251.69580045556938, "E(100, 500, 1600)");
    assert_eq!(equilibrium_cant(0.0, 500.0, 1500.0), 0.0);
    assert_eq!(equilibrium_cant(100.0, 0.0, 1500.0), 0.0);
    near(equilibrium_cant(120.0, 400.0, 1500.0), 424.7366632687734, "E(120, 400)");
    // ---- rampShape and the constants
    near(ramp_shape("bloss", 0.25), 0.15625, "bloss 0.25");
    near(ramp_shape("bloss", 0.5), 0.5, "bloss 0.5");
    near(ramp_shape("bloss", 0.75), 0.84375, "bloss 0.75");
    near(ramp_shape("helmert", 0.25), 0.125, "helmert 0.25");
    near(ramp_shape("helmert", 0.75), 0.875, "helmert 0.75");
    near(ramp_shape("sinehalf", 0.25), 0.1464466094067262, "sinehalf 0.25");
    near(ramp_shape("sinehalf", 0.5), 0.49999999999999994, "sinehalf 0.5");
    near(ramp_shape("sine", 0.25), 0.09084505690810465, "sine 0.25");
    near(ramp_shape("sine", 0.5), 0.5, "sine 0.5");
    assert_eq!(ramp_shape("clothoid", 0.25), 0.25);
    assert_eq!(ramp_shape("zzz", 0.3), 0.3);
    assert_eq!(gauges().as_array().map(|a| a.len()), Some(8));
    same(&gauges()[0], &json!({ "key": "standard", "mm": 1435 }), "the first gauge");
    let prof = rail_profiles();
    assert_eq!(prof.as_object().map(|o| o.len()), Some(5));
    near(prof["60E1"]["head"].as_f64().unwrap(), 72.0, "60E1 head");
    assert_eq!(sleepers(), ["concrete", "timber", "steel", "composite"]);
    assert_eq!(pivots(), ["low", "inner", "centre"]);
    assert_eq!(MAX_TRACKS, 6);
    same(
        &more_limits(),
        &json!({ "m": { "grade": 12.5, "vRadius": 0.35, "vLength": 20, "radius": 0, "elementTime": 1.8, "defRate": 55 }, "ft": { "grade": 10, "vRadius": 0.35, "vLength": 100, "radius": 0, "elementTime": 1.8, "defRate": 55 } }),
        "MORE_LIMITS",
    );
    near(ramp_peak("sinehalf").unwrap(), 1.5707963267948966, "RAMP_PEAK sinehalf");
    assert_eq!(ramp_peak("bloss"), Some(1.5));
    assert_eq!(ramp_peak("zzz"), None);
    assert_eq!(shape_of("clothoid"), Some("linear"));
    assert_eq!(shape_of("cubic"), Some("linear"));
    assert_eq!(shape_of("zzz"), None);
    assert_eq!(cant_type("sinehalf"), Some("COSINECURVE"));
    assert_eq!(cant_type("zzz"), None);
    // ---- rail-standard: the document names and the clause cleaning
    let std = standards();
    assert_eq!(std["none"], json!({ "id": "none", "docs": [] }));
    assert_eq!(std["eu"]["docs"].as_array().map(|a| a.len()), Some(4));
    assert_eq!(std["eu"]["docs"][0]["ref"], json!("EN 13803"));
    same(
        &std["eu"]["docs"][0]["for"],
        &json!(["cant", "deficiency", "excess", "gradient", "rate", "grade", "vertical", "radius", "element", "defrate"]),
        "the alignment doc's limits",
    );
    assert_eq!(std["eu"]["docs"][3]["for"].as_array().map(|a| a.len()), Some(0));
    assert_eq!(CITE_KEYS.len(), 12);
    assert_eq!(CITE_KEYS[11], "defrate");
    assert_eq!(clean_std(Some(&json!("eu"))), "eu");
    assert_eq!(clean_std(Some(&json!("none"))), "none");
    assert_eq!(clean_std(Some(&json!("xx"))), "none");
    assert_eq!(clean_std(None), "none");
    same(
        &clean_cites(Some(&json!({ "cant": " EN 13803 5.2 ", "gauge": "   ", "x": 5, "turnout": "EN 13232" }))),
        &json!({ "cant": "EN 13803 5.2", "turnout": "EN 13232" }),
        "cleanCites",
    );
    same(&clean_cites(None), &json!({}), "cleanCites(null)");
    same(
        &cite_of(Some(&json!({ "std": "eu", "cites": { "cant": "EN 13803 5.2" } })), "cant"),
        &json!({ "std": "eu", "clause": "EN 13803 5.2", "placeholder": true }),
        "citeOf",
    );
    same(
        &cite_of(Some(&json!({ "std": "zz" })), "turnout"),
        &json!({ "std": "none", "clause": "", "placeholder": true }),
        "citeOf unknown std",
    );
    same(&cite_of(None, "gauge"), &json!({ "std": "none", "clause": "", "placeholder": true }), "citeOf(null)");
    // ---- rail-clearance: the outlines, cleanClearance, outlineOf
    let o = outlines();
    assert_eq!(o["box"].as_array().map(|a| a.len()), Some(4));
    assert_eq!(o["shaped"].as_array().map(|a| a.len()), Some(10));
    same(&o["box"][0], &json!({ "o": -1.7, "z": 0.2 }), "the box's first point");
    same(
        &clean_clearance(Some(
            &json!({ "on": true, "outline": "shaped", "length": 25, "bogie": 16, "step": 5, "platform": { "side": "L", "offset": 2, "height": 0.8 } }),
        )),
        &json!({ "on": true, "outline": "shaped", "points": [], "length": 25, "bogie": 16, "step": 5, "platform": { "side": "L", "offset": 2, "height": 0.8 } }),
        "cleanClearance shaped",
    );
    same(
        &clean_clearance(Some(
            &json!({ "outline": "custom", "points": [{ "o": -2, "z": 0 }, { "o": 2, "z": 0 }, { "o": 2, "z": 4 }, { "o": 30, "z": 4 }, { "o": 0.5, "z": -3 }] }),
        )),
        &json!({ "on": false, "outline": "custom", "points": [{ "o": -2, "z": 0 }, { "o": 2, "z": 0 }, { "o": 2, "z": 4 }], "length": 20, "bogie": 14, "step": 0, "platform": { "side": "", "offset": 1.75, "height": 0.76 } }),
        "cleanClearance custom: two points out of range dropped",
    );
    same(
        &clean_clearance(Some(&json!({ "outline": "custom", "points": [{ "o": -2, "z": 0 }, { "o": 2, "z": 0 }] }))),
        &json!({ "on": false, "outline": "box", "points": [{ "o": -2, "z": 0 }, { "o": 2, "z": 0 }], "length": 20, "bogie": 14, "step": 0, "platform": { "side": "", "offset": 1.75, "height": 0.76 } }),
        "cleanClearance custom with two points: box, the points kept",
    );
    same(
        &clean_clearance(Some(&json!({ "outline": "nope" }))),
        &json!({ "on": false, "outline": "box", "points": [], "length": 20, "bogie": 14, "step": 0, "platform": { "side": "", "offset": 1.75, "height": 0.76 } }),
        "cleanClearance unknown outline",
    );
    assert_eq!(clean_clearance(None), Value::Null);
    assert_eq!(outline_of(Some(&clean_clearance(Some(&json!({ "outline": "box" }))))).as_array().map(|a| a.len()), Some(4));
    assert_eq!(outline_of(Some(&json!({ "outline": "shaped" }))).as_array().map(|a| a.len()), Some(10));
    assert_eq!(outline_of(None).as_array().map(|a| a.len()), Some(4));
    assert_eq!(
        outline_of(Some(&json!({ "outline": "custom", "points": [{ "o": 0, "z": 0 }, { "o": 1, "z": 0 }, { "o": 1, "z": 1 }] })))
            .as_array()
            .map(|a| a.len()),
        Some(3)
    );
    // ---- envelopeOn: the box straight, the box with 80 mm cant, the shaped outline on a 500 m curve, and a negative cant
    let e1 = envelope_on(&json!({ "outline": o["box"].clone() }));
    same(
        &e1,
        &json!({
            "poly": [{ "o": -1.7, "z": 0.2 }, { "o": 1.7000000000000002, "z": 0.2 }, { "o": 1.7000000000000002, "z": 4.3 }, { "o": -1.7, "z": 4.3 }],
            "left": 1.7, "right": 1.7000000000000002, "top": 4.3, "inside": 0, "outside": 0, "tilt": 0
        }),
        "the box without cant",
    );
    let e2 = envelope_on(&json!({ "outline": o["box"].clone(), "hL": 0, "hR": 80, "base": 1500 }));
    near(e2["tilt"].as_f64().unwrap(), 0.053358649702308976, "env2 tilt");
    near(e2["left"].as_f64().unwrap(), 1.9279812600632076, "env2 left");
    near(e2["right"].as_f64().unwrap(), 1.6858464075314303, "env2 right");
    near(e2["top"].as_f64().unwrap(), 4.4245467560755705, "env2 top");
    near(e2["poly"][0]["o"].as_f64().unwrap(), -1.7093145933965408, "env2 p0 o");
    near(e2["poly"][0]["z"].as_f64().unwrap(), 0.14904868632909635, "env2 p0 z");
    near(e2["poly"][3]["o"].as_f64().unwrap(), -1.9279812600632076, "env2 p3 o");
    near(e2["poly"][3]["z"].as_f64().unwrap(), 4.243213422742238, "env2 p3 z");
    let e3 = envelope_on(&json!({ "outline": o["shaped"].clone(), "kappa": 0.002, "length": 20, "bogie": 14 }));
    same(
        &e3,
        &json!({
            "poly": [
                { "o": -1.299, "z": 0.13 }, { "o": 1.301, "z": 0.13 }, { "o": 1.301, "z": 0.4 }, { "o": 1.7009999999999998, "z": 0.4 },
                { "o": 1.7009999999999998, "z": 3.5 }, { "o": 1.151, "z": 4.35 }, { "o": -1.149, "z": 4.35 }, { "o": -1.6989999999999998, "z": 3.5 },
                { "o": -1.6989999999999998, "z": 0.4 }, { "o": -1.299, "z": 0.4 }
            ],
            "left": 1.6989999999999998, "right": 1.7009999999999998, "top": 4.35, "inside": 0.049, "outside": 0.051, "tilt": 0
        }),
        "the shaped outline on a 500 m curve (inside 0.049, outside 0.051)",
    );
    let e4 = envelope_on(&json!({ "outline": o["box"].clone(), "hL": 80, "hR": 0, "kappa": -0.002, "length": 20, "bogie": 14 }));
    near(e4["tilt"].as_f64().unwrap(), -0.053358649702308976, "env4 tilt");
    near(e4["inside"].as_f64().unwrap(), 0.049, "env4 inside");
    near(e4["outside"].as_f64().unwrap(), 0.051, "env4 outside");
    near(e4["poly"][0]["o"].as_f64().unwrap(), -1.7368464075314303, "env4 p0 o");
    near(e4["poly"][2]["o"].as_f64().unwrap(), 1.9769812600632075, "env4 p2 o");
    // ---- envelopeEdges: the two plan edges
    let rows = json!([{ "sta": 10, "x": 100, "y": 200, "dir": 0, "left": 2, "right": 3 }, { "sta": 20, "x": 110, "y": 200, "dir": std::f64::consts::FRAC_PI_2, "left": 2, "right": 3 }]);
    same(
        &envelope_edges(&rows),
        &json!({ "left": [{ "x": 100, "y": 202 }, { "x": 108, "y": 200 }], "right": [{ "x": 100, "y": 197 }, { "x": 113, "y": 200 }] }),
        "the envelope's two plan edges",
    );
}
