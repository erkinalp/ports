//! solar.js's PV options model (0.8 EG.15): the defaults and `cleanOptions` (bounded numbers, numeric text coerced,
//! azimuth null / 0..360, orientation, rounded counts).

use cc_civil::solar::{
    clean_options, clean_solar, clean_solar_array, defaults, horizon_profile, keep_outs_of, module_geometry, plan_ground, region_of,
    summary_of, table_rows, yield_ground,
};
use serde_json::{Value, json};

const RAD: f64 = std::f64::consts::PI / 180.0;

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b}");
}

fn v3j(v: &Value) -> [f64; 3] {
    [v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap()]
}

fn near3(a: [f64; 3], b: [f64; 3], tol: f64, m: &str) {
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() <= tol, "{m}: {a:?} vs {b:?}");
    }
}

fn poly(x0: f64, y0: f64, x1: f64, y1: f64) -> Value {
    json!([{ "x": x0, "y": y0 }, { "x": x1, "y": y0 }, { "x": x1, "y": y1 }, { "x": x0, "y": y1 }])
}

fn base() -> Value {
    json!({
        "units": "m", "site": { "lat": 40, "lon": -105, "tz": -7 }, "polygon": poly(0.0, 0.0, 120.0, 200.0),
        "tilt": 25, "perRow": 12, "stack": 2, "step": 0.02, "setback": 3, "colGap": 0.5
    })
}

fn with(mut v: Value, k: &str, val: Value) -> Value {
    v[k] = val;
    v
}

#[test]
fn the_pv_options_defaults_and_cleaning() {
    assert_eq!(clean_options(None), defaults(), "no options → the defaults");
    assert_eq!(clean_options(Some(&json!({}))), defaults(), "an empty object → the defaults");
    assert_eq!(defaults()["orient"], json!("portrait"));
    assert_eq!(defaults()["azimuth"], Value::Null);
    assert_eq!(defaults()["tilt"].as_f64(), Some(25.0));
    assert_eq!(defaults()["perRow"].as_f64(), Some(12.0));
    assert_eq!(defaults()["maxTables"].as_f64(), Some(4000.0));
    let c = clean_options(Some(&json!({
        "tilt": "30", "azimuth": 180, "perRow": 12.6, "stack": 2.4, "orient": "landscape", "gap": 0.05,
        "colGap": 9, "clearance": "0.2", "setback": -1, "maxSlope": 20, "step": 0.5, "hours": 4.5, "maxTables": 99999.6, "unknown": 1
    })));
    assert_eq!(c["tilt"].as_f64(), Some(30.0), "numeric text coerced");
    assert_eq!(c["azimuth"].as_f64(), Some(180.0));
    assert_eq!(c["perRow"].as_f64(), Some(13.0), "Math.round");
    assert_eq!(c["stack"].as_f64(), Some(2.0), "2.4 rounds to 2");
    assert_eq!(c["orient"], json!("landscape"));
    assert_eq!(c["gap"].as_f64(), Some(0.05));
    assert_eq!(c["colGap"].as_f64(), Some(0.5), "9 is over 5: the default");
    assert_eq!(c["clearance"].as_f64(), Some(0.2));
    assert_eq!(c["setback"].as_f64(), Some(3.0), "-1 is under 0: the default");
    assert_eq!(c["step"].as_f64(), Some(0.5));
    assert_eq!(c["hours"].as_f64(), Some(0.0), "4.5 is over 4: the default 0");
    assert_eq!(c["maxTables"].as_f64(), Some(4000.0), "99999.6 over 20000");
    assert!(c.get("unknown").is_none(), "unknown fields dropped");
    assert_eq!(c.as_object().unwrap().len(), 15, "the 15 option keys");
    let a = clean_options(Some(&json!({ "azimuth": "", "tilt": null, "orient": "other" })));
    assert_eq!(a["azimuth"], Value::Null, "an empty azimuth is null");
    assert_eq!(a["tilt"].as_f64(), Some(25.0), "null tilt is the default");
    assert_eq!(a["orient"], json!("portrait"), "an unknown orientation is portrait");
    let b = clean_options(Some(&json!({ "azimuth": 400, "tilt": 100 })));
    assert_eq!(b["azimuth"], Value::Null, "out-of-range azimuth is null");
    assert_eq!(b["tilt"].as_f64(), Some(25.0));
    assert_eq!(b["azimuth"].as_f64(), None);
}

#[test]
fn the_solar_arrays_clean() {
    let next = |_id: &str, p: &str| format!("{p}1");
    let a = clean_solar_array(
        Some(&json!({
            "id": "sa7", "name": "  Roof \u{0001}array  ",
            "region": { "kind": "poly", "pts": [{ "x": 0, "y": 0 }, { "x": 10, "y": 0 }, { "x": 10, "y": 10 }, { "x": "bad", "y": 1 }] },
            "keep": ["p1", "  ", "", "x".repeat(90)],
            "ground": "fg", "site": { "lat": 40.0, "lon": -105.0, "tz": -7, "north": [0, 1] },
            "module": cc_civil::pv::starter_module(),
            "options": { "tilt": 30 },
            "summary": { "count": 10, "modules": 20, "kwp": 8.0, "kwh": 12000 },
            "unknown": 1
        })),
        &next,
    )
    .expect("a clean array");
    assert_eq!(a["id"], json!("sa7"));
    assert_eq!(a["name"], json!("Roof  array"), "controls blanked to a space and the ends trimmed");
    assert_eq!(a["region"]["pts"].as_array().unwrap().len(), 3, "the bad point dropped");
    assert_eq!(a["keep"].as_array().unwrap().len(), 2, "empty kept ids dropped");
    assert_eq!(a["keep"][0], json!("p1"));
    assert_eq!(a["ground"], json!("fg"));
    assert_eq!(a["site"]["lat"].as_f64(), Some(40.0));
    assert_eq!(a["site"]["tz"].as_f64(), Some(-7.0));
    assert_eq!(a["site"]["north"], json!([0.0, 1.0]));
    assert!(a["module"]["id"].is_string(), "the module cleaned");
    assert_eq!(a["options"]["tilt"].as_f64(), Some(30.0));
    assert_eq!(a["summary"]["count"].as_f64(), Some(10.0));
    assert_eq!(a["summary"]["kwh"].as_f64(), Some(12000.0));
    assert!(a.get("unknown").is_none());
    // an invalid id is generated; a non-poly region has a ref; defaults
    let b = clean_solar_array(Some(&json!({ "id": "bad", "region": { "kind": "parcel", "ref": "r1" } })), &next).expect("clean");
    assert_eq!(b["id"], json!("sa1"), "generated by id()");
    assert_eq!(b["name"], json!("Solar array"), "the default name");
    assert_eq!(b["region"]["ref"], json!("r1"));
    assert_eq!(b["ground"], json!("auto"));
    assert!(b["site"].is_null(), "no site");
    // a polygon with fewer than 3 points, no region, or no valid kind is refused
    assert!(
        clean_solar_array(Some(&json!({ "region": { "kind": "poly", "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 1 }] } })), &next).is_none()
    );
    assert!(clean_solar_array(Some(&json!({})), &next).is_none());
    assert!(clean_solar_array(Some(&json!({ "region": { "kind": "other" } })), &next).is_none());
    // cleanSolar keeps the valid arrays and none when there are none
    let s = clean_solar(Some(&json!({ "arrays": [{ "id": "sa2", "region": { "kind": "pad", "ref": "p1" } }, { "region": {} }, { "id": "sa3", "region": { "kind": "parcel", "ref": "r2" } }] })), &next).expect("arrays");
    assert_eq!(s["arrays"].as_array().unwrap().len(), 2);
    assert!(clean_solar(Some(&json!({ "arrays": [{ "region": {} }] })), &next).is_none());
    assert!(clean_solar(None, &next).is_none());
}

#[test]
fn the_array_region_keep_outs_and_summary() {
    let state = json!({
        "pads": [{ "id": "p1", "pts": [{ "x": 0, "y": 0 }, { "x": 10, "y": 0 }, { "x": 10, "y": 10 }] }, { "id": "p2", "pts": [{ "x": 0, "y": 0 }] }],
        "parcels": [{ "id": "r1", "pts": [{ "x": 1, "y": 2 }, { "x": 3, "y": 4 }, { "x": 5, "y": 6 }, { "x": 7, "y": 8 }] }]
    });
    let arr = json!({ "region": { "kind": "poly", "pts": [{ "x": 0, "y": 0 }, { "x": 1, "y": 0 }, { "x": 1, "y": 1 }] } });
    assert_eq!(region_of(&state, Some(&arr)).as_array().unwrap().len(), 3);
    let par = json!({ "region": { "kind": "parcel", "ref": "r1" } });
    assert_eq!(region_of(&state, Some(&par)).as_array().unwrap().len(), 4, "the parcel's corners");
    let pad = json!({ "region": { "kind": "pad", "ref": "p1" } });
    assert_eq!(region_of(&state, Some(&pad)).as_array().unwrap().len(), 3, "the pad's corners");
    assert_eq!(region_of(&state, Some(&pad)).as_array().unwrap()[0], json!({ "x": 0, "y": 0 }));
    assert_eq!(region_of(&state, Some(&json!({ "region": { "kind": "pad", "ref": "p2" } }))), Value::Null, "fewer than 3 points");
    assert_eq!(region_of(&state, Some(&json!({ "region": { "kind": "parcel", "ref": "gone" } }))), Value::Null);
    let k = keep_outs_of(&state, Some(&json!({ "keep": ["p1", "p2", "r1", "gone"] })));
    assert_eq!(k.len(), 2, "p1 and r1");
    assert_eq!(k[0].as_array().unwrap().len(), 3);
    assert_eq!(k[1].as_array().unwrap().len(), 4);
    assert!(keep_outs_of(&state, Some(&json!({ "keep": [] }))).is_empty());
    assert!(keep_outs_of(&state, None).is_empty());
    let plan = json!({ "ok": true, "count": 10, "modules": 20, "kwp": 8.0 });
    assert_eq!(summary_of(Some(&plan), None), json!({ "count": 10, "modules": 20, "kwp": 8.0 }));
    let y = json!({ "ok": true, "res": { "total": { "acKwh": 11999.6 } } });
    let s = summary_of(Some(&plan), Some(&y));
    assert_eq!(s["kwh"].as_f64(), Some(12000.0), "rounded");
    assert_eq!(summary_of(Some(&json!({ "ok": false })), Some(&y)), Value::Null);
    assert_eq!(summary_of(None, None), Value::Null);
    assert!(summary_of(Some(&plan), Some(&json!({ "ok": false }))).get("kwh").is_none());
}

#[test]
fn the_ground_planner_lays_tables_on_a_plane() {
    let flat_g = |_x: f64, _y: f64| 100.0;
    let b = base();
    let flat = plan_ground(&b, Some(&flat_g));
    assert_eq!(flat["ok"], json!(true));
    assert_eq!(flat["count"].as_f64(), Some(224.0));
    assert_eq!(flat["modules"].as_f64(), Some(5376.0));
    assert_eq!(flat["kwp"].as_f64(), Some(2150.4));
    assert_eq!(flat["perTable"].as_f64(), Some(24.0));
    assert_eq!(flat["azimuth"].as_f64(), Some(180.0));
    assert_eq!(flat["units"], json!("m"));
    near(flat["flatPitch"].as_f64().unwrap(), 6.065_424_797_679_285, 1e-9, "flat pitch");
    near(flat["pitch"]["min"].as_f64().unwrap(), 6.079_450_174_294_379, 1e-6, "pitch min");
    near(flat["pitch"]["max"].as_f64().unwrap(), 6.079_450_174_296_454, 1e-6, "pitch max");
    near(flat["pitch"]["mean"].as_f64().unwrap(), 6.079_450_174_295_363, 1e-6, "pitch mean");
    assert!(
        (flat["pitch"]["mean"].as_f64().unwrap() - flat["flatPitch"].as_f64().unwrap()).abs() <= 0.03,
        "the winter rule on flat ground"
    );
    near(flat["size"]["across"].as_f64().unwrap(), 13.828, 1e-9, "across");
    near(flat["size"]["slant"].as_f64().unwrap(), 3.464, 1e-9, "slant");
    near(flat["size"]["depth"].as_f64().unwrap(), 3.139_450_174_294_955_4, 1e-6, "depth");
    near(flat["size"]["height"].as_f64().unwrap(), 1.463_949_658_669_782_9, 1e-6, "height");
    near(flat["sun"]["elevation"].as_f64().unwrap(), 26.580_124_763_983_783, 1e-9, "sun elevation");
    near(flat["sun"]["azimuth"].as_f64().unwrap(), 180.000_000_058_059_2, 1e-6, "sun azimuth");
    for k in ["steep", "pile", "outside", "ground", "keep"] {
        assert_eq!(flat["skipped"][k].as_f64(), Some(0.0), "skipped {k}");
    }
    assert_eq!(flat["notes"], json!([{ "key": "solar.note.starter" }]));
    let t1 = &flat["tables"][0];
    assert_eq!(t1["id"], json!("t1"));
    assert_eq!(t1["col"].as_f64(), Some(1.0), "the first column is outside the setback");
    near(t1["x"].as_f64().unwrap(), 21.241_999_999_999_997, 1e-6, "t1 x");
    near(t1["y"].as_f64().unwrap(), 2.999_999_999_999_988, 1e-6, "t1 y");
    near(t1["z0"].as_f64().unwrap(), 100.6, 1e-6, "t1 z0");
    near(t1["pileMax"].as_f64().unwrap(), 0.599_999_999_999_994_3, 1e-6, "t1 pileMax");
    near(t1["slopeDeg"].as_f64().unwrap(), 0.0, 1e-9, "t1 slope");
    let c = t1["corners"].as_array().unwrap();
    near3(v3j(&c[0]), [14.327_999_999_999_998, 2.999_999_999_999_987, 100.6], 1e-6, "t1 lower left");
    near3(v3j(&c[2]), [28.156, 6.139_450_174_294_945, 102.063_949_658_669_77], 1e-6, "t1 upper right");
    let last = flat["tables"].as_array().unwrap().last().unwrap();
    assert_eq!(last["id"], json!("t224"));
    assert_eq!(last["col"].as_f64(), Some(7.0));
    near(last["x"].as_f64().unwrap(), 107.209_999_999_999_98, 1e-6, "last x");
    near(last["y"].as_f64().unwrap(), 191.462_955_403_156_37, 1e-6, "last y");
    // every corner keeps the 3 m setback
    for t in flat["tables"].as_array().unwrap() {
        for c in t["corners"].as_array().unwrap() {
            let (cx, cy) = (c[0].as_f64().unwrap(), c[1].as_f64().unwrap());
            assert!(
                (3.0 - 1e-6..=117.0 + 1e-6).contains(&cx) && (3.0 - 1e-6..=197.0 + 1e-6).contains(&cy),
                "corner ({cx}, {cy}) keeps the setback"
            );
        }
    }
    // the closed-form row pitch on a slope along the rows: (H + D tanE) / (tan γ + tanE)
    let size = &flat["size"];
    let (h, d) = (size["height"].as_f64().unwrap(), size["depth"].as_f64().unwrap());
    let sun = &flat["sun"];
    let tan_e = (sun["elevation"].as_f64().unwrap() * RAD).tan() / 0.2_f64.max(((sun["azimuth"].as_f64().unwrap() - 180.0) * RAD).cos());
    for (g, count, mean) in [(5.0, 259u64, 5.179_450_174_295_216), (-5.0, 182, 7.359_450_174_295_437), (8.0, 287, 4.739_450_174_295_188)] {
        let slope = |_x: f64, y: f64| 100.0 + y * (g * RAD).tan();
        let r = plan_ground(&b, Some(&slope));
        assert_eq!(r["ok"], json!(true));
        assert_eq!(r["count"].as_f64(), Some(count as f64), "count on a {g}° slope");
        let want = (h + d * tan_e) / ((g * RAD).tan() + tan_e);
        let got = r["pitch"]["mean"].as_f64().unwrap();
        assert!((got - want).abs() <= 0.04, "{g}° slope pitch {got} vs closed form {want}");
        near(got, mean, 1e-5, "the ported slope pitch");
        if g > 0.0 {
            assert!(got < flat["pitch"]["mean"].as_f64().unwrap(), "rising ground behind: rows closer");
        } else {
            assert!(got > flat["pitch"]["mean"].as_f64().unwrap(), "falling ground behind: rows farther");
        }
    }
    // too steep: nothing placed, counted, and the note says why
    let steep_g = |_x: f64, y: f64| 100.0 + y * (20.0 * RAD).tan();
    let steep = plan_ground(&b, Some(&steep_g));
    assert_eq!(steep["ok"], json!(true));
    assert_eq!(steep["count"].as_f64(), Some(0.0));
    assert_eq!(steep["skipped"]["steep"].as_f64(), Some(5348.0));
    assert!(
        steep["notes"].as_array().unwrap().iter().any(|n| n["key"] == json!("solar.note.steep")
            && n["vars"]["n"].as_f64() == Some(5348.0)
            && n["vars"]["deg"].as_f64() == Some(15.0)),
        "the steep note: {}",
        steep["notes"]
    );
    // a step in the ground: the planner steps across the steep band
    let hump = |_x: f64, y: f64| 100.0 + if y > 100.0 { 6.0 } else { 0.0 };
    let hb = with(with(b.clone(), "polygon", poly(0.0, 0.0, 40.0, 200.0)), "maxPile", json!(2));
    let hr = plan_ground(&hb, Some(&hump));
    assert_eq!(hr["ok"], json!(true));
    assert_eq!(hr["count"].as_f64(), Some(32.0));
    assert_eq!(hr["skipped"]["steep"].as_f64(), Some(11.0));
    assert!(hr["notes"].as_array().unwrap().iter().any(|n| n["key"] == json!("solar.note.steep") && n["vars"]["n"].as_f64() == Some(11.0)));
    // a keep-out pond is left empty
    let ko = plan_ground(&with(b.clone(), "keepOut", json!([poly(40.0, 60.0, 80.0, 120.0)])), Some(&flat_g));
    assert_eq!(ko["ok"], json!(true));
    assert_eq!(ko["count"].as_f64(), Some(180.0));
    assert_eq!(ko["skipped"]["keep"].as_f64(), Some(1044.0));
    near(ko["pitch"]["mean"].as_f64().unwrap(), 7.545_577_341_925_596, 1e-5, "keep-out pitch mean");
    for t in ko["tables"].as_array().unwrap() {
        for c in t["corners"].as_array().unwrap() {
            let (cx, cy) = (c[0].as_f64().unwrap(), c[1].as_f64().unwrap());
            assert!(!(cx > 39.0 && cx < 81.0 && cy > 59.0 && cy < 121.0), "a corner inside the keep-out ({cx}, {cy})");
        }
    }
    // off the surface: no table where there is no elevation
    let edge_g = |_x: f64, y: f64| if y < 100.0 { 100.0 } else { f64::NAN };
    let edge = plan_ground(&b, Some(&edge_g));
    assert_eq!(edge["ok"], json!(true));
    assert_eq!(edge["count"].as_f64(), Some(112.0));
    for t in edge["tables"].as_array().unwrap() {
        for c in t["corners"].as_array().unwrap() {
            assert!(c[1].as_f64().unwrap() < 100.0, "a corner off the surface");
        }
    }
    near(edge["tables"][111]["y"].as_f64().unwrap(), 94.191_752_614_423_66, 1e-5, "last table before the edge");
    // refusals
    assert_eq!(plan_ground(&b, None)["error"], json!("solar.err.noground"));
    assert_eq!(plan_ground(&with(b.clone(), "polygon", json!([])), Some(&flat_g))["error"], json!("solar.err.region"));
    assert_eq!(plan_ground(&with(b.clone(), "site", Value::Null), Some(&flat_g))["error"], json!("solar.err.nosite"));
    assert_eq!(plan_ground(&with(b.clone(), "module", json!({ "id": "x", "wp": -1 })), Some(&flat_g))["error"], json!("solar.err.module"));
    let polar_g = |_x: f64, _y: f64| 100.0;
    let polar = plan_ground(&with(b.clone(), "site", json!({ "lat": 85, "lon": 0, "tz": 0 })), Some(&polar_g));
    assert_eq!(polar["ok"], json!(false));
    assert_eq!(polar["error"], json!("pv.err.polar"));
}

#[test]
fn the_table_modules_come_from_the_ground_layout() {
    let flat_g = |_x: f64, _y: f64| 100.0;
    let b = with(base(), "polygon", poly(0.0, 0.0, 40.0, 60.0));
    let small = plan_ground(&b, Some(&flat_g));
    assert_eq!(small["ok"], json!(true));
    assert_eq!(small["count"].as_f64(), Some(9.0));
    assert_eq!(small["modules"].as_f64(), Some(216.0));
    assert_eq!(small["kwp"].as_f64(), Some(86.4));
    let table = &small["tables"][0];
    let mg = module_geometry(table, &small);
    assert_eq!(mg.len(), 24, "2 stack rows x 12 across");
    assert_eq!(mg[0]["row"].as_f64(), Some(0.0));
    assert_eq!(mg[0]["col"].as_f64(), Some(0.0));
    assert_eq!(mg[0]["table"].as_f64(), Some(0.0));
    near3(v3j(&mg[0]["c"]), [14894.999_999_999_996, 3780.331_004_638_552_3, 100_963.874_323_358_74], 1e-5, "first module centre");
    let c = mg[0]["corners"].as_array().unwrap();
    near3(v3j(&c[0]), [14_327.999_999_999_996, 2999.999_999_999_997, 100_600.0], 1e-5, "first module lower left");
    near3(v3j(&c[2]), [15_461.999_999_999_996, 4560.662_009_277_108, 101_327.748_646_717_49], 1e-5, "first module upper right");
    let last = mg.last().unwrap();
    assert_eq!(last["row"].as_f64(), Some(1.0));
    assert_eq!(last["col"].as_f64(), Some(11.0));
    near3(v3j(&last["c"]), [27_588.999_999_999_996, 5359.119_169_656_398, 101_700.075_335_311_03], 1e-5, "last module centre");
    // exactly pv.js groundLayout for one table placed at its lower edge's middle
    let mid: Vec<f64> = table["corners"][0]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(i, v)| (v.as_f64().unwrap() + table["corners"][1][i].as_f64().unwrap()) / 2.0)
        .collect();
    let o = &small["options"];
    let g = cc_civil::pv::ground_layout(
        &json!({
            "site": small["site"], "module": small["module"], "orient": o["orient"], "perRow": o["perRow"], "stack": o["stack"], "rows": 1,
            "tilt": o["tilt"], "azimuth": small["azimuth"], "gap": o["gap"].as_f64().unwrap() * 1000.0,
            "origin": [mid[0] * 1000.0, mid[1] * 1000.0, mid[2] * 1000.0], "clearance": 0, "pitchMm": 1e6
        }),
        None,
    );
    assert_eq!(Value::Array(mg.clone()), g["modules"], "moduleGeometry equals groundLayout's modules");
}

#[test]
fn the_horizon_profile_and_table_rows() {
    let site = json!({ "lat": 40, "lon": -105, "tz": -7 });
    // a 30 m hill 20..60 m south of the array, 30 m high (the test-civilcraft-solar.mjs hill)
    let hill = |_x: f64, y: f64| 100.0 + if y < -20.0 && y > -60.0 { 30.0 } else { 0.0 };
    let h = horizon_profile(&hill, 20.0, 30.0, Some("m"), Some(1500.0), None, None, Some(&site));
    let az = h["az"].as_array().unwrap();
    let el = h["el"].as_array().unwrap();
    assert_eq!(az.len(), 72, "every 5 degrees");
    assert_eq!(az[0].as_f64(), Some(0.0));
    assert_eq!(az[71].as_f64(), Some(355.0));
    near(el[36].as_f64().unwrap(), 25.407_718_108_948_472, 1e-9, "the hill due south (180°)");
    near(el[19].as_f64().unwrap(), 2.813_133_380_741_141_4, 1e-9, "east-south-east");
    near(el[20].as_f64().unwrap(), 5.612_768_784_009_167, 1e-9, "100°");
    near(el[35].as_f64().unwrap(), 25.407_718_108_948_472, 1e-9, "175°");
    near(el[37].as_f64().unwrap(), 25.407_718_108_948_472, 1e-9, "185°");
    near(el[53].as_f64().unwrap(), 2.813_133_380_741_141_4, 1e-9, "265°");
    assert_eq!(el[0].as_f64(), Some(0.0), "due north sees flat ground");
    assert_eq!(el[71].as_f64(), Some(0.0));
    // a plane rising to the north: the observer 1.5 m up sees a small angle at every bearing
    let plane = |_x: f64, y: f64| 100.0 + y * (5.0 * RAD).tan();
    let p = horizon_profile(&plane, 0.0, 0.0, Some("m"), Some(100.0), Some(10.0), Some(1.5), None);
    let pel = p["el"].as_array().unwrap();
    near(pel[0].as_f64().unwrap(), 4.146_042_689_570_296, 1e-9, "due north on a 5° plane");
    near(pel[16].as_f64().unwrap(), 0.011_014_940_888_883_195, 1e-12, "80°");
    assert_eq!(pel[17].as_f64(), Some(0.0), "85°: the ground drops below the observer");
    assert_eq!(pel[36].as_f64(), Some(0.0), "south: below the observer");
    // no ground under the observer: empty
    let nan_g = |_x: f64, y: f64| if y < 0.0 { f64::NAN } else { 100.0 };
    let n = horizon_profile(&nan_g, 0.0, -5.0, Some("m"), Some(100.0), None, None, None);
    assert!(n["az"].as_array().unwrap().is_empty() && n["el"].as_array().unwrap().is_empty());
    // a run of NaN stops that bearing at the last finite sample
    let n2 = horizon_profile(&nan_g, 0.0, 5.0, Some("m"), Some(100.0), None, None, None);
    assert_eq!(n2["az"].as_array().unwrap().len(), 72);
    assert!(n2["el"].as_array().unwrap().iter().all(|v| v.as_f64() == Some(0.0)));
    // site.north rotates the bearings: north is +X, so 0° looks east (the raised strip lies north)
    let rot_g = |x: f64, _y: f64| 100.0 + if x > 20.0 && x < 60.0 { 20.0 } else { 0.0 };
    let r = horizon_profile(&rot_g, 10.0, 10.0, Some("m"), Some(100.0), Some(10.0), Some(1.5), Some(&json!({ "north": [1, 0] })));
    let rel = r["el"].as_array().unwrap();
    near(rel[0].as_f64().unwrap(), 42.768_825_391_968_75, 1e-9, "rotated 0° (east)");
    near(rel[60].as_f64().unwrap(), 31.660_751_096_636_6, 1e-9, "rotated 300°");
    assert_eq!(rel[17].as_f64(), Some(0.0), "rotated 85°");
    // units 'ft' is the default: the 0.1 slope stays 0.1 per foot, so the angles are the same shape
    let ft_g = |_x: f64, y: f64| 100.0 + y * 0.1;
    let f = horizon_profile(&ft_g, 0.0, 0.0, None, Some(100.0), Some(10.0), None, None);
    let fel = f["el"].as_array().unwrap();
    near(fel[0].as_f64().unwrap(), 4.858_462_919_034_285, 1e-9, "feet: due north");
    near(fel[56].as_f64().unwrap(), 0.135_493_824_772_549_7, 1e-9, "feet: 280°");
    // table rows: id, one-based column, x, y, z0, pileMax, slopeDeg
    let slope_g = |_x: f64, y: f64| 100.0 + y * (5.0 * RAD).tan();
    let b = with(base(), "polygon", poly(0.0, 0.0, 40.0, 60.0));
    let small = plan_ground(&b, Some(&slope_g));
    assert_eq!(small["ok"], json!(true));
    let rows = table_rows(&small);
    assert_eq!(rows.len(), 10);
    assert_eq!(rows.len() as f64, small["count"].as_f64().unwrap());
    assert_eq!(rows[0].as_array().unwrap().len(), 7);
    assert_eq!(rows[0][0], json!("t1"));
    assert_eq!(rows[0][1].as_f64(), Some(2.0), "col 1 is one-based");
    near(rows[0][2].as_f64().unwrap(), 21.241_999_999_999_997, 1e-6, "row x");
    near(rows[0][3].as_f64().unwrap(), 2.999_999_999_999_998, 1e-6, "row y");
    near(rows[0][4].as_f64().unwrap(), 100.862_465_990_577_76, 1e-6, "row z0");
    near(rows[0][5].as_f64().unwrap(), 0.599_999_999_999_994_3, 1e-6, "row pileMax");
    near(rows[0][6].as_f64().unwrap(), 5.000_000_000_000_088, 1e-6, "row slopeDeg");
    let last = rows.last().unwrap();
    assert_eq!(last[0], json!("t10"));
    near(last[3].as_f64().unwrap(), 49.615_051_568_655_64, 1e-6, "last y");
    near(last[4].as_f64().unwrap(), 104.940_754_552_511_48, 1e-6, "last z0");
    assert!(table_rows(&json!({ "tables": [] })).is_empty());
}

#[test]
fn the_yield_of_the_tables() {
    let poly_g = |_x: f64, _y: f64| 100.0;
    let b = with(base(), "polygon", poly(0.0, 0.0, 40.0, 60.0));
    let small = plan_ground(&b, Some(&poly_g));
    assert_eq!(small["ok"], json!(true));
    // tables plus their own table obstructions and a flat horizon
    let y0 = yield_ground(&small, &json!({}), Some(&poly_g));
    assert_eq!(y0["ok"], json!(true));
    let res = &y0["res"];
    assert_eq!(res["total"]["acKwh"].as_f64(), Some(152570.0));
    assert_eq!(res["total"]["dcKwh"].as_f64(), Some(168805.0));
    assert_eq!(res["total"]["pr"].as_f64(), Some(0.838));
    assert_eq!(res["total"]["kwp"].as_f64(), Some(86.4));
    assert_eq!(res["total"]["specificKwhKwp"].as_f64(), Some(1766.0));
    assert_eq!(res["total"]["shadeLossPct"].as_f64(), Some(0.2));
    assert_eq!(res["arrays"][0]["annual"]["acKwh"].as_f64(), Some(152570.0));
    assert_eq!(res["arrays"][0]["annual"]["specificKwhKwp"].as_f64(), Some(1766.0));
    assert_eq!(res["arrays"][0]["annual"]["poaKwhM2"].as_f64(), Some(2106.7));
    assert_eq!(res["arrays"][0]["annual"]["shadeLossPct"].as_f64(), Some(0.2));
    assert_eq!(res["arrays"][0]["annual"]["beamLossPct"].as_f64(), Some(0.3));
    assert_eq!(res["arrays"][0]["monthly"][0]["acKwh"].as_f64(), Some(8318.5));
    assert_eq!(res["arrays"][0]["monthly"][0]["shadeLossPct"].as_f64(), Some(1.9));
    assert_eq!(res["arrays"][0]["monthly"][0]["beamLossPct"].as_f64(), Some(2.3));
    assert_eq!(res["arrays"][0]["monthly"][5]["acKwh"].as_f64(), Some(15870.1));
    assert_eq!(res["arrays"][0]["id"], json!("ground"));
    assert_eq!(res["arrays"][0]["name"], json!("Ground array"));
    assert_eq!(res["arrays"][0]["modules"].as_f64(), Some(216.0));
    assert_eq!(res["arrays"][0]["tilt"].as_f64(), Some(25.0));
    assert_eq!(res["arrays"][0]["azimuth"].as_f64(), Some(180.0));
    assert_eq!(
        y0["notes"],
        json!([{ "key": "pv.note.clear" }, { "key": "pv.note.linear" }, { "key": "pv.note.temp" }, { "key": "pv.note.starter" }])
    );
    let shade = &y0["shade"];
    assert_eq!(shade["info"]["samples"].as_f64(), Some(864.0));
    assert_eq!(shade["info"]["rays"].as_f64(), Some(117_504.0));
    assert_eq!(shade["horizon"]["az"].as_array().unwrap().len(), 72);
    assert_eq!(shade["horizon"]["el"][36].as_f64(), Some(0.0), "flat ground: no horizon");
    assert_eq!(shade["frac"][0][11].as_f64(), Some(0.0));
    assert_eq!(shade["frac"][5][12].as_f64(), Some(0.0));
    assert_eq!(shade["frac"][11][11].as_f64(), Some(0.0));
    // a 30 m hill 20..60 m south: the horizon takes the winter sun, the year's energy drops
    let hill = |_x: f64, y: f64| 100.0 + if y < -20.0 && y > -60.0 { 30.0 } else { 0.0 };
    let y1 = yield_ground(&small, &json!({}), Some(&hill));
    assert_eq!(y1["ok"], json!(true));
    assert_eq!(y1["res"]["total"]["acKwh"].as_f64(), Some(139855.0));
    let r = y1["res"]["total"]["acKwh"].as_f64().unwrap() / y0["res"]["total"]["acKwh"].as_f64().unwrap();
    assert!(r < 0.97, "the hill takes beam: {r}");
    assert!((y1["shade"]["horizon"]["el"][36].as_f64().unwrap() - 29.683_140_179_123_296).abs() < 1e-9);
    assert_eq!(y1["res"]["total"]["shadeLossPct"].as_f64(), Some(8.4));
    assert_eq!(y1["shade"]["frac"][5][8].as_f64(), Some(0.0));
    assert_eq!(y1["shade"]["frac"][5][12].as_f64(), Some(0.0));
    assert_eq!(y1["shade"]["frac"][0][12].as_f64(), Some(1.0), "January noon: the hill hides the sun");
    assert_eq!(y1["shade"]["info"]["samples"].as_f64(), Some(864.0));
    assert_eq!(y1["shade"]["info"]["rays"].as_f64(), Some(117_504.0));
    // shading off: no shade grid, no horizon, slightly more energy
    let y2 = yield_ground(&small, &json!({ "shading": false }), Some(&poly_g));
    assert_eq!(y2["ok"], json!(true));
    assert_eq!(y2["res"]["total"]["acKwh"].as_f64(), Some(152939.0));
    assert_eq!(y2["shade"]["frac"], Value::Null);
    assert_eq!(y2["shade"]["horizon"], Value::Null);
    assert_eq!(y2["shade"]["info"], Value::Null);
    // monthly sky, monthly temperatures, a custom loss chain and albedo
    let y3 = yield_ground(
        &small,
        &json!({
            "sky": { "mode": "monthly", "ghi": [3.0, 3.5, 4.2, 5.1, 5.8, 6.4, 6.2, 5.7, 4.9, 3.9, 3.1, 2.8] },
            "tAmb": [5, 6, 8, 12, 17, 22, 25, 24, 19, 13, 8, 5], "albedo": 0.3, "losses": { "soiling": 0.03, "label": "mine" }
        }),
        None,
    );
    assert_eq!(y3["ok"], json!(true));
    assert_eq!(y3["res"]["total"]["acKwh"].as_f64(), Some(143573.0));
    assert_eq!(y3["res"]["total"]["pr"].as_f64(), Some(0.853));
    assert_eq!(y3["notes"][0], json!({ "key": "pv.note.diffuse" }));
    assert_eq!(y3["res"]["inputs"]["sky"], json!("monthly"));
    assert_eq!(y3["res"]["inputs"]["albedo"].as_f64(), Some(0.3));
    assert_eq!(y3["res"]["inputs"]["chain"].as_f64(), Some(0.895));
    assert_eq!(y3["res"]["inputs"]["losses"]["soiling"].as_f64(), Some(0.03));
    assert_eq!(y3["res"]["inputs"]["losses"]["label"], json!("mine"));
    assert_eq!(y3["shade"]["horizon"], Value::Null, "no ground: no horizon, the shade grid still runs");
    // no tables: refused
    assert_eq!(yield_ground(&json!({ "ok": true, "count": 0, "tables": [] }), &json!({}), None)["error"], json!("solar.err.noarray"));
    assert_eq!(yield_ground(&json!({ "ok": false }), &json!({}), None)["error"], json!("solar.err.noarray"));
}
