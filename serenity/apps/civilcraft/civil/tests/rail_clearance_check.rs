//! rail-clearance.js (C10): the sweep along the alignment, the check against obstacles / spacing / platform, the plan
//! items and other tracks as obstacles — against the reference JS (closures standing in for `al`).

use cc_civil::i18n::{self, F};
use cc_civil::project::js_stringify;
use cc_civil::rail_clearance::{
    CheckOpts, RailAlign, SweepOpts, check, clean_clearance, clearance_scene_items, envelope_edges, other_track_obstacles, sweep,
};
use serde_json::{Map, Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

/// Compare two JSON values: the same structure and key order (so the JS's object shapes match), numbers within `tol`.
fn near_same(got: &Value, want: &Value, tol: f64, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            assert!((x - y).abs() <= tol * y.abs().max(1.0), "{path}: {x} vs {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length {} vs {}", a.len(), b.len());
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                near_same(x, y, tol, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let ka: Vec<&String> = a.keys().collect();
            let kb: Vec<&String> = b.keys().collect();
            assert_eq!(ka, kb, "{path}: keys / order");
            for (k, v) in a {
                near_same(v, &b[k], tol, &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

/// A warning as `check` builds it: `{ code, severity, text, hard, msg: { key, vars }, ref, about, part, [limit], [value], unit }`.
fn warn(code: &str, part: &str, vars: &[(&str, &str)], limit: Option<f64>, value: Option<f64>, unit: &str) -> Value {
    let mut m = Map::new();
    let mut vm = Map::new();
    let mut fills: Vec<(&str, F)> = Vec::new();
    for (k, v) in vars {
        vm.insert((*k).to_string(), json!(v));
        fills.push((k, F::from(*v)));
    }
    let text = i18n::t(code, &fills);
    m.insert("code".into(), json!(code));
    m.insert("severity".into(), json!("warning"));
    m.insert("text".into(), json!(text));
    m.insert("hard".into(), json!(false));
    m.insert("msg".into(), json!({ "key": code, "vars": Value::Object(vm) }));
    m.insert("ref".into(), json!(""));
    m.insert("about".into(), json!({ "kind": "alignment", "id": "" }));
    m.insert("part".into(), json!(part));
    if let Some(l) = limit {
        m.insert("limit".into(), json!(l));
    }
    if let Some(v) = value {
        m.insert("value".into(), json!(v));
    }
    m.insert("unit".into(), json!(unit));
    Value::Object(m)
}

fn box_poly() -> Value {
    json!([{ "o": -1.7, "z": 0.2 }, { "o": 1.7000000000000002, "z": 0.2 }, { "o": 1.7000000000000002, "z": 4.3 }, { "o": -1.7, "z": 4.3 }])
}

fn row(sta: f64) -> Value {
    json!({
        "sta": sta, "x": sta, "y": 0, "dir": 0, "polys": [box_poly()], "left": 1.7, "right": 1.7000000000000002, "top": 4.3,
        "one": { "left": 1.7, "right": 1.7000000000000002 }, "centres": [0]
    })
}

#[test]
fn the_clearance_sweep_check_and_plan_items() {
    let cl = clean_clearance(Some(&json!({ "outline": "box" })));
    let point_at = |sta: f64| (sta, 0.0, 0.0);
    let station_offset = |x: f64, y: f64| Some((x, y, false));
    let no_keys: Vec<f64> = Vec::new();
    let al = RailAlign {
        ok: true,
        start: 0.0,
        end: 100.0,
        length: 100.0,
        point_at: &point_at,
        key_stations: &no_keys,
        station_offset: &station_offset,
    };
    let flat_cant = |_: f64| (0.0, 0.0);
    let flat_curv = |_: f64| 0.0;
    // ---- sweep: the box straight, every 20 m
    let opts = SweepOpts { units: "m", base: 1500.0, cant_at: &flat_cant, curvature_at: &flat_curv, tracks: &[0.0], step: 20.0 };
    let s1 = sweep(&al, Some(&cl), &opts);
    let s1_want = Value::Array([0.0, 20.0, 40.0, 60.0, 80.0, 100.0].iter().map(|s| row(*s)).collect());
    same(&s1, &s1_want, "sweep of the box straight: six stations, one track");
    // the default step: the alignment's length / 400 or 5 ft (5 m here) — 21 stations; a key station joins them
    let auto = SweepOpts { units: "m", base: 1500.0, cant_at: &flat_cant, curvature_at: &flat_curv, tracks: &[0.0], step: 0.0 };
    let s_auto = sweep(&al, Some(&cl), &auto);
    assert_eq!(s_auto.as_array().map(|a| a.len()), Some(21), "0, 5, ..., 100");
    assert_eq!(s_auto[1]["sta"].as_f64(), Some(5.0));
    assert_eq!(s_auto[20]["sta"].as_f64(), Some(100.0));
    let keys = vec![33.0];
    let al_keys = RailAlign {
        ok: true,
        start: 0.0,
        end: 100.0,
        length: 100.0,
        point_at: &point_at,
        key_stations: &keys,
        station_offset: &station_offset,
    };
    let s_keys = sweep(&al_keys, Some(&cl), &auto);
    assert_eq!(s_keys.as_array().map(|a| a.len()), Some(22), "the 21 + the key station 33");
    assert_eq!(s_keys[7]["sta"].as_f64(), Some(33.0));
    assert_eq!(s_keys[8]["sta"].as_f64(), Some(35.0));
    same(&sweep(&al, None, &opts), &json!([]), "no clearance settings: no rows");
    // ---- sweep with two tracks (centres -2 and 2), a step, a 500 m curve, and 80 mm cant from station 50
    let cant_step = |sta: f64| if sta < 50.0 { (0.0, 0.0) } else { (0.0, 80.0) };
    let curv = |_: f64| 0.002;
    let opts2 = SweepOpts { units: "m", base: 1500.0, cant_at: &cant_step, curvature_at: &curv, tracks: &[-2.0, 2.0], step: 25.0 };
    let s2 = sweep(&al, Some(&cl), &opts2);
    let stas: Vec<f64> = s2.as_array().map(|a| a.iter().map(|r| r["sta"].as_f64().unwrap()).collect()).unwrap_or_default();
    assert_eq!(stas, vec![0.0, 25.0, 50.0, 75.0, 100.0], "the stations");
    near_same(
        &s2[0],
        &json!({
            "sta": 0, "x": 0, "y": 0, "dir": 0,
            "polys": [
                [{ "o": -3.7489999999999997, "z": 0.2 }, { "o": -0.2489999999999999, "z": 0.2 }, { "o": -0.2489999999999999, "z": 4.3 }, { "o": -3.7489999999999997, "z": 4.3 }],
                [{ "o": 0.2510000000000001, "z": 0.2 }, { "o": 3.7510000000000003, "z": 0.2 }, { "o": 3.7510000000000003, "z": 4.3 }, { "o": 0.2510000000000001, "z": 4.3 }]
            ],
            "left": 3.7489999999999997, "right": 3.7510000000000003, "top": 4.3,
            "one": { "left": 1.7489999999999999, "right": 1.7510000000000001 }, "centres": [-2, 2]
        }),
        1e-12,
        "sweep row 0: two tracks, 500 m curve, no cant",
    );
    let r2_want = json!({
        "sta": 50, "x": 50, "y": 0, "dir": 0,
        "polys": [
            [{ "o": -3.7583145933965407, "z": 0.14904868632909635 }, { "o": -0.26315359246856973, "z": 0.3303820196624297 }, { "o": -0.4818202591352365, "z": 4.4245467560755705 }, { "o": -3.9769812600632077, "z": 4.243213422742238 }],
            [{ "o": 0.24168540660345927, "z": 0.14904868632909635 }, { "o": 3.7368464075314303, "z": 0.3303820196624297 }, { "o": 3.5181797408647633, "z": 4.4245467560755705 }, { "o": 0.023018739936792487, "z": 4.243213422742238 }]
        ],
        "left": 3.9769812600632077, "right": 3.7368464075314303, "top": 4.4245467560755705,
        "one": { "left": 1.9769812600632075, "right": 1.7368464075314303 }, "centres": [-2, 2]
    });
    near_same(&s2[2], &r2_want, 1e-12, "sweep row at 50: 80 mm cant tilted the section");
    for (k, sta) in [(3usize, 75.0f64), (4, 100.0)] {
        let mut want = r2_want.clone();
        want["sta"] = json!(sta);
        want["x"] = json!(sta);
        near_same(&s2[k], &want, 1e-12, &format!("sweep row at {sta}: same cant as 50"));
    }
    // ---- envelopeEdges and clearanceSceneItems (exact)
    same(
        &envelope_edges(&s1),
        &json!({
            "left": [{ "x": 0, "y": 1.7 }, { "x": 20, "y": 1.7 }, { "x": 40, "y": 1.7 }, { "x": 60, "y": 1.7 }, { "x": 80, "y": 1.7 }, { "x": 100, "y": 1.7 }],
            "right": [{ "x": 0, "y": -1.7000000000000002 }, { "x": 20, "y": -1.7000000000000002 }, { "x": 40, "y": -1.7000000000000002 }, { "x": 60, "y": -1.7000000000000002 }, { "x": 80, "y": -1.7000000000000002 }, { "x": 100, "y": -1.7000000000000002 }]
        }),
        "the two plan edges of the straight sweep",
    );
    same(
        &clearance_scene_items(&json!({ "rows": s1, "hits": [{ "sta": 40, "off": 1.0 }] }), 1.0),
        &json!([
            { "layer": "C-RAIL-CLRN", "kind": "poly", "dashed": true, "pts": [{ "x": 0, "y": 1.7 }, { "x": 20, "y": 1.7 }, { "x": 40, "y": 1.7 }, { "x": 60, "y": 1.7 }, { "x": 80, "y": 1.7 }, { "x": 100, "y": 1.7 }] },
            { "layer": "C-RAIL-CLRN", "kind": "poly", "dashed": true, "pts": [{ "x": 0, "y": -1.7000000000000002 }, { "x": 20, "y": -1.7000000000000002 }, { "x": 40, "y": -1.7000000000000002 }, { "x": 60, "y": -1.7000000000000002 }, { "x": 80, "y": -1.7000000000000002 }, { "x": 100, "y": -1.7000000000000002 }] },
            { "layer": "C-RAIL-CLRN", "kind": "poly", "pts": [{ "x": 38.5, "y": -2.5 }, { "x": 41.5, "y": 0.5 }] },
            { "layer": "C-RAIL-CLRN", "kind": "poly", "pts": [{ "x": 38.5, "y": 0.5 }, { "x": 41.5, "y": -2.5 }] }
        ]),
        "the envelope's edges and the cross at the hit",
    );
    same(&clearance_scene_items(&json!({ "rows": [], "hits": [] }), 1.0), &json!([]), "no rows: no items");
    // ---- check: obstacles — a pole beside the track, a sign with height, a far pole, a wall drawn as one segment
    let z_none = |_: f64| None;
    let z_zero = |_: f64| Some(0.0);
    let obstacles = json!([
        { "id": "p1", "name": "Pole", "kind": "pole", "pts": [{ "x": 40, "y": 1.0, "z": null }] },
        { "id": "p2", "name": "Sign", "kind": "sign", "pts": [{ "x": 30, "y": 0, "z": 3.0 }] },
        { "id": "p3", "name": "Far", "kind": "pole", "pts": [{ "x": 20, "y": 5, "z": null }] },
        { "id": "l1", "name": "Wall", "kind": "wall", "pts": [{ "x": 10, "y": 1.0, "z": null }, { "x": 60, "y": 1.0, "z": null }] }
    ]);
    let c1 =
        check(&al, &s1, &CheckOpts { units: "m", obstacles: &obstacles, z_at: &z_zero, centres: 0.0, platform: None, id: "", name: "" });
    near_same(
        &c1,
        &json!({
            "warnings": [
                warn("rail.clear.hit", "cl-pole-p1", &[("name", ""), ("what", "Pole"), ("sta", "40"), ("off", "1"), ("u", "m")], None, Some(1.0), "m"),
                warn("rail.clear.hit", "cl-sign-p2", &[("name", ""), ("what", "Sign"), ("sta", "30"), ("off", "0"), ("u", "m")], None, Some(0.0), "m"),
                warn("rail.clear.hit", "cl-wall-l1", &[("name", ""), ("what", "Wall"), ("sta", "10"), ("off", "1"), ("u", "m")], None, Some(1.0), "m")
            ],
            "hits": [
                { "id": "p1", "kind": "pole", "name": "Pole", "sta": 40, "off": 1, "z": null, "depth": 0.7000000000000002, "plan": true },
                { "id": "p2", "kind": "sign", "name": "Sign", "sta": 30, "off": 0, "z": 3, "depth": 1.7, "plan": false },
                { "id": "l1", "kind": "wall", "name": "Wall", "sta": 10, "off": 1, "z": null, "depth": 0.7000000000000002, "plan": true }
            ],
            "spacing": null,
            "platform": null
        }),
        1e-12,
        "check 1: three hits of four obstacles (the far pole misses), the wall densified, the sign with height",
    );
    // ---- another track as an obstacle (reach), two tracks with centres 4: spacing needed, the hit depth in the reach
    let track_obs = json!([{ "id": "t2", "name": "Track 2", "kind": "track", "reach": 3.5, "pts": [{ "x": 60, "y": 4.5, "z": null }] }]);
    let c2 =
        check(&al, &s2, &CheckOpts { units: "m", obstacles: &track_obs, z_at: &z_none, centres: 4.0, platform: None, id: "", name: "" });
    near_same(
        &c2,
        &json!({
            "warnings": [
                warn("rail.clear.track", "cl-track-t2", &[("name", ""), ("what", "Track 2"), ("sta", "60"), ("off", "4.5"), ("u", "m")], None, Some(4.5), "m")
            ],
            "hits": [{ "id": "t2", "kind": "track", "name": "Track 2", "sta": 60, "off": 4.5, "z": null, "depth": 2.7368464075314307, "plan": true }],
            "spacing": { "need": 3.504845895920813, "have": 4, "sta": 50 },
            "platform": null
        }),
        1e-9,
        "check 2: a track obstacle hits by its reach; the envelopes need 3.5048 m (the cant tilt decides), 4 m have",
    );
    // ---- spacing too small (overlapping envelopes) and a platform edge inside the envelope
    let opts3 = SweepOpts { units: "m", base: 1500.0, cant_at: &flat_cant, curvature_at: &flat_curv, tracks: &[-0.5, 0.5], step: 50.0 };
    let s3r = sweep(&al, Some(&cl), &opts3);
    assert_eq!(s3r.as_array().map(|a| a.len()), Some(3), "stations 0, 50, 100");
    let platform_r = json!({ "side": "R", "offset": 0.5, "height": 0.76 });
    let c3 = check(
        &al,
        &s3r,
        &CheckOpts { units: "m", obstacles: &json!([]), z_at: &z_none, centres: 1.0, platform: Some(&platform_r), id: "", name: "" },
    );
    near_same(
        &c3,
        &json!({
            "warnings": [
                warn("rail.clear.spacing", "cl-spacing", &[("name", ""), ("have", "1"), ("need", "3.4"), ("sta", "0"), ("u", "m")], Some(3.400000000000001), Some(1.0), "m"),
                warn("rail.clear.platform", "cl-platform", &[("name", ""), ("by", "1.2"), ("sta", "0"), ("u", "m")], None, Some(-1.2000000000000002), "m")
            ],
            "hits": [],
            "spacing": { "need": 3.400000000000001, "have": 1, "sta": 0 },
            "platform": { "gap": -1.2000000000000002, "sta": 0 }
        }),
        1e-9,
        "check 3: the centres 1 m overlap the envelopes; the R platform edge 0.5 m out is 1.2 m inside",
    );
    // ---- a platform on the curved two-track sweep, left side
    let platform_l = json!({ "side": "L", "offset": 1.75, "height": 0.76 });
    let c4 = check(
        &al,
        &s2,
        &CheckOpts { units: "m", obstacles: &json!([]), z_at: &z_none, centres: 2.0, platform: Some(&platform_l), id: "", name: "" },
    );
    near_same(
        &c4,
        &json!({
            "warnings": [
                warn("rail.clear.platform", "cl-platform", &[("name", ""), ("by", "0.04"), ("sta", "50"), ("u", "m")], None, Some(-0.04094510434492982), "m")
            ],
            "hits": [],
            "spacing": { "need": 3.504845895920813, "have": 2, "sta": 50 },
            "platform": { "gap": -0.04094510434492982, "sta": 50 }
        }),
        1e-9,
        "check 4: the L platform edge is 0.04 m inside the cant-swung envelope at station 50 (no spacing warning: the rows do not overlap)",
    );
    // ---- a refused alignment or no rows: the empty result
    let bad = RailAlign {
        ok: false,
        start: 0.0,
        end: 100.0,
        length: 100.0,
        point_at: &point_at,
        key_stations: &no_keys,
        station_offset: &station_offset,
    };
    same(
        &check(&bad, &s1, &CheckOpts { units: "m", obstacles: &json!([]), z_at: &z_none, centres: 0.0, platform: None, id: "", name: "" }),
        &json!({ "warnings": [], "hits": [], "spacing": null, "platform": null }),
        "an alignment that did not build",
    );
    same(
        &check(
            &al,
            &json!([]),
            &CheckOpts { units: "m", obstacles: &json!([]), z_at: &z_none, centres: 0.0, platform: None, id: "", name: "" },
        ),
        &json!({ "warnings": [], "hits": [], "spacing": null, "platform": null }),
        "no sweep rows",
    );
    // ---- other tracks as obstacles
    same(
        &other_track_obstacles(Some(&json!([
            { "id": "a", "name": "Track A", "reach": 3.2, "pts": [{ "x": 1, "y": 2 }] },
            { "id": "b", "pts": [{ "x": 3, "y": 4 }] }
        ]))),
        &json!([
            { "id": "a", "name": "Track A", "kind": "track", "reach": 3.2, "pts": [{ "x": 1, "y": 2, "z": null }] },
            { "id": "b", "kind": "track", "reach": 0, "pts": [{ "x": 3, "y": 4, "z": null }] }
        ]),
        "otherTrackObstacles: one with a name and a reach, one without either",
    );
    same(&other_track_obstacles(None), &json!([]), "no other tracks");
}
