//! rail-turnouts.js (CV.1): turnouts and crossovers placed on a railway alignment — the placement, the checks, the plan
//! items and the 3D lines, against the reference JS imported in Node.

use cc_civil::i18n::{self, F};
use cc_civil::profile::{Profile, Pvi, VCurve};
use cc_civil::project::js_stringify;
use cc_civil::rail::rail_defaults;
use cc_civil::rail_clearance::RailAlign;
use cc_civil::rail_turnouts::{default_label, place_all, place_turnout, turnout_checks, turnout_lines_3d, turnout_scene_items};
use serde_json::{Map, Value, json};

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

fn keys_of(v: &Value) -> Vec<String> {
    v.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()
}

/// The placed turnout's fields the oracle picked (the full centre / rails arrays are checked by length and ends).
fn pick(p: &Value) -> Value {
    let mut m = Map::new();
    m.insert("keys".into(), json!(keys_of(p)));
    for k in ["ok", "id", "name", "n", "side", "gauge", "theta", "beta", "R", "lead", "toeSta", "frogSta", "endSta", "toe", "frog"] {
        if let Some(v) = p.get(k) {
            m.insert(k.into(), v.clone());
        }
    }
    if p.get("ok") == Some(&Value::Bool(true)) {
        m.insert("nCentre".into(), json!(p["centre"].as_array().map(|a| a.len())));
        m.insert("centre0".into(), p["centre"][0].clone());
        if let Some(c) = p["centre"].get(112) {
            m.insert("centre112".into(), c.clone());
        }
        m.insert("centreLast".into(), p["centre"].as_array().and_then(|a| a.last()).cloned().unwrap_or(Value::Null));
        m.insert("nStas".into(), json!(p["stas"].as_array().map(|a| a.len())));
        m.insert("stas0".into(), p["stas"][0].clone());
        m.insert("stasLast".into(), p["stas"].as_array().and_then(|a| a.last()).cloned().unwrap_or(Value::Null));
        let lens: Vec<usize> =
            p["rails"].as_array().map(|a| a.iter().map(|r| r.as_array().map(|x| x.len()).unwrap_or(0)).collect()).unwrap_or_default();
        m.insert("railsN".into(), json!(lens));
        m.insert("rails00".into(), p["rails"][0][0].clone());
        m.insert("rails01".into(), p["rails"][0][1].clone());
        m.insert("rails0Last".into(), p["rails"][0].as_array().and_then(|a| a.last()).cloned().unwrap_or(Value::Null));
        m.insert("rails10".into(), p["rails"][1][0].clone());
    }
    if let Some(v) = p.get("speed") {
        m.insert("speed".into(), v.clone());
    }
    match p.get("crossover") {
        Some(Value::Object(c)) => {
            let mut cm = Map::new();
            for k in ["spacing", "straight", "length"] {
                if let Some(v) = c.get(k) {
                    cm.insert(k.into(), v.clone());
                }
            }
            cm.insert("nCentre".into(), json!(c["centre"].as_array().map(|a| a.len())));
            if let Some(v) = c.get("far") {
                cm.insert("far".into(), v.clone());
            }
            m.insert("crossover".into(), Value::Object(cm));
        }
        Some(v) => {
            m.insert("crossover".into(), v.clone());
        }
        None => {}
    }
    for k in ["problems", "show", "branch"] {
        if let Some(v) = p.get(k) {
            m.insert(k.into(), v.clone());
        }
    }
    if let Some(v) = p.get("station") {
        m.insert("station".into(), v.clone());
    }
    Value::Object(m)
}

/// A warning as turnoutChecks builds it: `{ code, severity, text, hard, msg: { key, vars }, ref, about, part, [value, unit] }`.
fn warn(id: &str, code: &str, severity: &str, part: &str, name: &str, vars: Vec<(&str, Value)>, value: Option<f64>) -> Value {
    let mut fills: Vec<(&str, F)> = vec![("name", F::from(name))];
    for (k, v) in &vars {
        fills.push((
            k,
            match v {
                Value::String(s) => F::from(s.as_str()),
                Value::Number(n) => F::from(n.as_f64().unwrap_or(f64::NAN)),
                _ => F::from(""),
            },
        ));
    }
    let text = i18n::t(code, &fills);
    let mut m = Map::new();
    m.insert("code".into(), json!(code));
    m.insert("severity".into(), json!(severity));
    m.insert("text".into(), json!(text));
    m.insert("hard".into(), json!(false));
    let mut vm = Map::new();
    vm.insert("name".into(), json!(name));
    for (k, v) in vars {
        vm.insert(k.to_string(), v);
    }
    m.insert("msg".into(), json!({ "key": code, "vars": Value::Object(vm) }));
    m.insert("ref".into(), json!(id));
    m.insert("about".into(), json!({ "kind": "alignment", "id": id }));
    m.insert("part".into(), json!(part));
    if let Some(v) = value {
        m.insert("value".into(), json!(v));
        m.insert("unit".into(), json!("km/h"));
    }
    Value::Object(m)
}

fn fake_profile() -> Profile {
    let pvi = |sta: f64| Pvi { sta, z: 0.0, l: None, k: None, r: 0.0 };
    Profile {
        pvis: vec![pvi(0.0), pvi(500.0)],
        grades: vec![],
        curves: vec![
            VCurve { i: 0, bvc: 40.0, evc: 70.0, ..Default::default() },
            VCurve { i: 1, bvc: 400.0, evc: 450.0, ..Default::default() },
        ],
        errors: vec![],
        start: 0.0,
        end: 500.0,
    }
}

fn fake_plan() -> Value {
    json!({
        "pivot": "low", "curves": [],
        "segments": [{ "start": 0, "length": 60, "type": "CONSTANTCANT", "startCant": 80, "startLeft": 0, "startRight": 80 }]
    })
}

#[test]
fn the_turnouts_placed_on_an_alignment_its_checks_items_and_lines() {
    let rail_m = rail_defaults("m");
    let point_at = |sta: f64| (sta * 2.0, 10.0, 0.3);
    let station_offset = |_x: f64, _y: f64| -> Option<(f64, f64, bool)> { None };
    let no_keys: Vec<f64> = vec![];
    let al = RailAlign {
        ok: true,
        start: 0.0,
        end: 500.0,
        length: 500.0,
        point_at: &point_at,
        key_stations: &no_keys,
        station_offset: &station_offset,
    };
    let t1 =
        json!({ "id": "t1", "name": "T1", "n": 9, "gauge": 1.435, "side": "L", "switchLength": 6.1, "switchAngle": null, "station": 50 });
    let t2 =
        json!({ "id": "t2", "name": "T2", "n": 12, "gauge": 1.435, "side": "R", "switchLength": 6.1, "switchAngle": null, "station": 600 });
    let t3 = json!({ "id": "t3", "name": "C3", "n": 9, "gauge": 1.435, "side": "L", "switchLength": 6.1, "switchAngle": null, "station": 100, "spacing": 4.5 });
    let t4 = json!({ "id": "t4", "name": "C4", "n": 9, "gauge": 1.435, "side": "L", "switchLength": 6.1, "switchAngle": null, "station": 100, "spacing": 2.5 });
    let t5 = json!({ "id": "t5", "name": "Bad", "n": 200, "gauge": 1.0, "switchLength": 6.1, "switchAngle": null, "station": 10 });
    // ---- the placed turnout (n = 9, station 50, the m rail: the cant deficiency limit 130): the tail past the frog is half the lead
    let p1 = place_turnout(&al, Some(&t1), "m", Some(&rail_m), None);
    near_same(
        &pick(&p1),
        &json!({
            "keys": ["ok", "id", "name", "n", "side", "gauge", "theta", "beta", "R", "lead", "toeSta", "frogSta", "endSta", "toe", "frog", "centre", "stas", "rails", "speed", "crossover", "problems", "show", "branch"],
            "ok": true, "id": "t1", "name": "T1", "n": 9, "side": "L", "gauge": 1.435,
            "theta": 0.11099701049143366, "beta": 0.0143, "R": 222.71338619482304, "lead": 27.584473906584083,
            "toeSta": 50, "frogSta": 77.58447390658408, "endSta": 77.58447390658408,
            "toe": { "x": 100, "y": 10, "dir": 0.3 }, "frog": { "x": 125.92838295973391, "y": 19.522677291413302 },
            "nCentre": 114, "centre0": { "x": 100, "y": 10 },
            "centre112": { "x": 125.92838295973391, "y": 19.522677291413302 },
            "centreLast": { "x": 138.5720430980723, "y": 25.033000193199264 },
            "nStas": 114, "stas0": 50, "stasLast": 91.29183555554818, "railsN": [114, 114],
            "rails00": { "x": 99.77818427379836, "y": 10.682351840042688 },
            "rails01": { "x": 100.01023145006376, "y": 10.757784644493139 },
            "rails0Last": { "x": 138.285384980508, "y": 25.69074890937779 },
            "rails10": { "x": 100.22181572620164, "y": 9.317648159957312 },
            "speed": 49.41913649278868, "crossover": null, "problems": [], "show": true,
            "branch": { "pis": [
                { "x": 100, "y": 10 },
                { "x": 116.04954048343134, "y": 15.217309119166623, "r": 222.71338619482304 },
                { "x": 151.21570323641072, "y": 30.54332309498522 }
            ] }
        }),
        1e-9,
        "placeTurnout t1",
    );
    assert_eq!(p1["centre"].as_array().map(|a| a.len()), Some(114), "113 centre points + the tail point");
    // ---- n = 12 to the right, station 600 clamped to the alignment's end 500 (the toe station is still 600), no rail
    let p2 = place_turnout(&al, Some(&t2), "m", None, None);
    near_same(
        &pick(&p2),
        &json!({
            "keys": ["ok", "id", "name", "n", "side", "gauge", "theta", "beta", "R", "lead", "toeSta", "frogSta", "endSta", "toe", "frog", "centre", "stas", "rails", "speed", "crossover", "problems", "show", "branch"],
            "ok": true, "id": "t2", "name": "T2", "n": 12, "side": "R", "gauge": 1.435,
            "theta": 0.08328515819717684, "beta": 0.0143, "R": 400.65056443704043, "lead": 33.699951510307535,
            "toeSta": 600, "frogSta": 633.6999515103075, "endSta": 633.6999515103075,
            "toe": { "x": 1000, "y": 10, "dir": 0.3 }, "frog": { "x": 1032.6188648561194, "y": 18.588108772907965 },
            "nCentre": 138, "centre0": { "x": 1000, "y": 10 },
            "centre112": { "x": 1026.7924603534889, "y": 17.259660030858104 },
            "centreLast": { "x": 1049.0747045270186, "y": 22.211232242364588 },
            "nStas": 138, "stas0": 600, "stasLast": 650.4915218035717, "railsN": [138, 138],
            "rails00": { "x": 999.7977875880939, "y": 10.688415855766788 },
            "rails01": { "x": 1000.031896952285, "y": 10.757182167272136 },
            "rails0Last": { "x": 1048.9204259021049, "y": 22.911949272195265 },
            "rails10": { "x": 1000.2022124119061, "y": 9.311584144233212 },
            "speed": 58.26988916598153, "crossover": null, "problems": [], "show": true,
            "branch": { "pis": [
                { "x": 1000, "y": 10 },
                { "x": 1019.1172885601458, "y": 15.615432876028121, "r": 400.65056443704043 },
                { "x": 1065.5305441979178, "y": 25.834355711821214 }
            ] }
        }),
        1e-9,
        "placeTurnout t2 (right side, the station clamped to the end)",
    );
    // ---- a crossover with room (spacing 4.5), a 10 m tail: the second turnout turned half a turn about the middle
    let p3 = place_turnout(&al, Some(&t3), "m", Some(&rail_m), Some(10.0));
    let p3p = pick(&p3);
    near_same(
        &p3p,
        &json!({
            "keys": ["ok", "id", "name", "n", "side", "gauge", "theta", "beta", "R", "lead", "toeSta", "frogSta", "endSta", "toe", "frog", "centre", "stas", "rails", "speed", "crossover", "problems", "show", "branch"],
            "ok": true, "id": "t3", "name": "C3", "n": 9, "side": "L", "gauge": 1.435,
            "theta": 0.11099701049143366, "beta": 0.0143, "R": 222.71338619482304, "lead": 27.584473906584083,
            "toeSta": 100, "frogSta": 127.58447390658408, "endSta": 169.7936700353904,
            "toe": { "x": 200, "y": 10, "dir": 0.3 }, "frog": { "x": 225.9283829597339, "y": 19.522677291413302 },
            "nCentre": 226, "centre0": { "x": 200, "y": 10 },
            "centre112": { "x": 225.9283829597339, "y": 19.522677291413302 },
            "centreLast": { "x": 265.3465987648248, "y": 34.92445399357713 },
            "nStas": 226, "stas0": 100, "stasLast": 169.7936700353904, "railsN": [226, 226],
            "rails00": { "x": 199.77818427379836, "y": 10.682351840042688 },
            "rails01": { "x": 200.01023145006374, "y": 10.757784644493139 },
            "rails0Last": { "x": 265.1247830386232, "y": 35.60680583361982 },
            "rails10": { "x": 200.22181572620164, "y": 9.317648159957312 },
            "speed": 49.41913649278868,
            "crossover": {
                "spacing": 4.5, "straight": 14.715277777777779, "length": 69.79367003539039, "nCentre": 226,
                "far": { "toeSta": 169.7936700353904, "x": 265.3465987648248, "y": 34.92445399357713 }
            },
            "problems": [], "show": true,
            "branch": { "pis": [
                { "x": 200, "y": 10 },
                { "x": 216.04954048343134, "y": 15.217309119166623, "r": 222.71338619482304 },
                { "x": 251.21570323641072, "y": 30.54332309498522 }
            ] }
        }),
        1e-9,
        "placeTurnout t3 (the crossover)",
    );
    assert_eq!(p3["crossover"]["centre"].as_array().map(|a| a.len()), Some(226), "the crossover's centreline: both turnouts");
    near_same(
        &p3["crossover"]["centre"][113],
        &json!({ "x": 239.41821580509094, "y": 25.401776702163836 }),
        1e-9,
        "the far turnout's start, 112 points after the near one's",
    );
    near_same(&p3["crossover"]["centre"][0], &json!({ "x": 200, "y": 10 }), 1e-9, "the crossover's centreline starts at the toe");
    // ---- a crossover without room (spacing 2.5): the turnout still builds, the problems carry tur.spacing
    let p4 = place_turnout(&al, Some(&t4), "m", Some(&rail_m), None);
    near_same(
        &pick(&p4),
        &json!({
            "keys": ["ok", "id", "name", "n", "side", "gauge", "theta", "beta", "R", "lead", "toeSta", "frogSta", "endSta", "toe", "frog", "centre", "stas", "rails", "speed", "crossover", "problems", "show", "branch"],
            "ok": true, "id": "t4", "name": "C4", "n": 9, "side": "L", "gauge": 1.435,
            "theta": 0.11099701049143366, "beta": 0.0143, "R": 222.71338619482304, "lead": 27.584473906584083,
            "toeSta": 100, "frogSta": 127.58447390658408, "endSta": 127.58447390658408,
            "toe": { "x": 200, "y": 10, "dir": 0.3 }, "frog": { "x": 225.9283829597339, "y": 19.522677291413302 },
            "nCentre": 114, "centre0": { "x": 200, "y": 10 },
            "centre112": { "x": 225.9283829597339, "y": 19.522677291413302 },
            "centreLast": { "x": 238.5720430980723, "y": 25.033000193199264 },
            "nStas": 114, "stas0": 100, "stasLast": 141.29183555554818, "railsN": [114, 114],
            "rails00": { "x": 199.77818427379836, "y": 10.682351840042688 },
            "rails01": { "x": 200.01023145006374, "y": 10.757784644493139 },
            "rails0Last": { "x": 238.285384980508, "y": 25.69074890937779 },
            "rails10": { "x": 200.22181572620164, "y": 9.317648159957312 },
            "speed": 49.41913649278868, "crossover": null,
            "problems": [{ "code": "tur.spacing", "min": 2.87 }], "show": true,
            "branch": { "pis": [
                { "x": 200, "y": 10 },
                { "x": 216.04954048343134, "y": 15.217309119166623, "r": 222.71338619482304 },
                { "x": 251.21570323641072, "y": 30.54332309498522 }
            ] }
        }),
        1e-9,
        "placeTurnout t4 (the refused crossover: ok with the spacing problem)",
    );
    // ---- a turnout that does not build, and the two refusals (no alignment, no item)
    let p5 = place_turnout(&al, Some(&t5), "m", Some(&rail_m), None);
    near_same(
        &p5,
        &json!({ "ok": false, "id": "t5", "name": "Bad", "station": 10, "problems": [{ "code": "tur.geometry", "theta": 0.004999989583372395, "beta": 0.0143 }] }),
        1e-9,
        "placeTurnout t5 (tur.geometry)",
    );
    assert_eq!(keys_of(&p5), vec!["ok", "id", "name", "station", "problems"], "the refused turnout's keys");
    let bad = RailAlign {
        ok: false,
        start: 0.0,
        end: 500.0,
        length: 500.0,
        point_at: &point_at,
        key_stations: &no_keys,
        station_offset: &station_offset,
    };
    near_same(
        &place_turnout(&bad, Some(&t1), "m", Some(&rail_m), None),
        &json!({ "ok": false, "id": "t1", "name": "T1", "problems": [{ "code": "tur.noalignment" }] }),
        1e-9,
        "placeTurnout without an alignment",
    );
    near_same(
        &place_turnout(&al, None, "m", Some(&rail_m), None),
        &json!({ "ok": false, "problems": [{ "code": "tur.noalignment" }] }),
        1e-9,
        "placeTurnout of no item",
    );
    // ---- placeAll: only the items of that alignment
    let list = json!([
        t1,
        { "id": "mine", "name": "Mine", "n": 9, "gauge": 1.435, "side": "L", "switchLength": 6.1, "switchAngle": null, "station": 50, "alignment": "a1" },
        t3, t2, null
    ]);
    let all = place_all(&al, Some(&list), "a1", "m", Some(&rail_m), None);
    let ids: Vec<String> =
        all.as_array().map(|a| a.iter().map(|p| p["id"].as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
    assert_eq!(ids, vec!["mine"], "only the item on alignment a1");
    assert_eq!(js_stringify(&all[0]["id"]), "\"mine\"");
    // ---- turnoutChecks: a turnout on a cant ramp and under a vertical curve, one on a curve, one out of range,
    //      one crossover without room, one refused; the two in line overlap
    let place = |t: &Value| place_turnout(&al, Some(t), "m", Some(&rail_m), None);
    let p1b = place(
        &json!({ "id": "t1b", "name": "T1B", "n": 9, "gauge": 1.435, "side": "L", "switchLength": 6.1, "switchAngle": null, "station": 60 }),
    );
    let arc1 = place(
        &json!({ "id": "arc1", "name": "A1", "n": 9, "gauge": 1.435, "side": "L", "switchLength": 6.1, "switchAngle": null, "station": 220 }),
    );
    let rng = place(
        &json!({ "id": "rng", "name": "Range", "n": 9, "gauge": 1.435, "side": "L", "switchLength": 6.1, "switchAngle": null, "station": 495 }),
    );
    let placed = json!([p1, p1b, arc1, rng, p4, p5]);
    let prof = fake_profile();
    let plan = fake_plan();
    let arcs = vec![(200.0, 100.0)];
    let got = turnout_checks(true, 0.0, 500.0, &arcs, Some(&prof), Some(&plan), Some(&placed), Some(60.0), "a1", "Alignment A");
    let sp = |id: &str, tn: &str| {
        warn(
            "a1",
            "rail.turnout.speed",
            "note",
            &format!("tu-{id}-speed"),
            "Alignment A",
            vec![("turnout", json!(tn)), ("v", json!("49")), ("line", json!("60")), ("r", json!("222.7"))],
            Some(49.41913649278868),
        )
    };
    let want = json!([
        warn("a1", "rail.turnout.cant", "warning", "tu-t1-cant", "Alignment A", vec![("turnout", json!("T1")), ("sta", json!("50"))], None),
        warn(
            "a1",
            "rail.turnout.vertical",
            "warning",
            "tu-t1-vert",
            "Alignment A",
            vec![("turnout", json!("T1")), ("pvi", json!(1))],
            None
        ),
        sp("t1", "T1"),
        warn(
            "a1",
            "rail.turnout.cant",
            "warning",
            "tu-t1b-cant",
            "Alignment A",
            vec![("turnout", json!("T1B")), ("sta", json!("60"))],
            None
        ),
        warn(
            "a1",
            "rail.turnout.vertical",
            "warning",
            "tu-t1b-vert",
            "Alignment A",
            vec![("turnout", json!("T1B")), ("pvi", json!(1))],
            None
        ),
        sp("t1b", "T1B"),
        warn(
            "a1",
            "rail.turnout.curve",
            "warning",
            "tu-arc1-curve",
            "Alignment A",
            vec![("turnout", json!("A1")), ("sta", json!("220"))],
            None
        ),
        sp("arc1", "A1"),
        warn(
            "a1",
            "rail.turnout.range",
            "warning",
            "tu-rng-range",
            "Alignment A",
            vec![("turnout", json!("Range")), ("from", json!("495")), ("to", json!("523"))],
            None
        ),
        warn("a1", "rail.turnout.spacing", "warning", "tu-t4-sp", "Alignment A", vec![("turnout", json!("C4"))], None),
        sp("t4", "C4"),
        warn("a1", "rail.turnout.geometry", "warning", "tu-t5", "Alignment A", vec![("turnout", json!("Bad"))], None),
        warn("a1", "rail.turnout.overlap", "warning", "tu-t1-t1b", "Alignment A", vec![("a", json!("T1")), ("b", json!("T1B"))], None)
    ]);
    near_same(&got, &want, 1e-9, "turnoutChecks: 13 warnings");
    assert_eq!(got.as_array().map(|a| a.len()), Some(13));
    near_same(
        &turnout_checks(false, 0.0, 500.0, &arcs, Some(&prof), Some(&plan), Some(&placed), Some(60.0), "a1", "Alignment A"),
        &json!([]),
        1e-9,
        "a refused alignment: no warnings",
    );
    near_same(
        &turnout_checks(true, 0.0, 500.0, &arcs, Some(&prof), Some(&plan), Some(&placed), None, "a1", "Alignment A"),
        &json!([
            warn(
                "a1",
                "rail.turnout.cant",
                "warning",
                "tu-t1-cant",
                "Alignment A",
                vec![("turnout", json!("T1")), ("sta", json!("50"))],
                None
            ),
            warn(
                "a1",
                "rail.turnout.vertical",
                "warning",
                "tu-t1-vert",
                "Alignment A",
                vec![("turnout", json!("T1")), ("pvi", json!(1))],
                None
            ),
            warn(
                "a1",
                "rail.turnout.cant",
                "warning",
                "tu-t1b-cant",
                "Alignment A",
                vec![("turnout", json!("T1B")), ("sta", json!("60"))],
                None
            ),
            warn(
                "a1",
                "rail.turnout.vertical",
                "warning",
                "tu-t1b-vert",
                "Alignment A",
                vec![("turnout", json!("T1B")), ("pvi", json!(1))],
                None
            ),
            warn(
                "a1",
                "rail.turnout.curve",
                "warning",
                "tu-arc1-curve",
                "Alignment A",
                vec![("turnout", json!("A1")), ("sta", json!("220"))],
                None
            ),
            warn(
                "a1",
                "rail.turnout.range",
                "warning",
                "tu-rng-range",
                "Alignment A",
                vec![("turnout", json!("Range")), ("from", json!("495")), ("to", json!("523"))],
                None
            ),
            warn("a1", "rail.turnout.spacing", "warning", "tu-t4-sp", "Alignment A", vec![("turnout", json!("C4"))], None),
            warn("a1", "rail.turnout.geometry", "warning", "tu-t5", "Alignment A", vec![("turnout", json!("Bad"))], None),
            warn("a1", "rail.turnout.overlap", "warning", "tu-t1-t1b", "Alignment A", vec![("a", json!("T1")), ("b", json!("T1B"))], None)
        ]),
        1e-9,
        "without a line speed: no speed notes",
    );
    // two placed turnouts one after the other (no profile or plan): the overlap alone
    let mut px = p1.clone();
    px["id"] = json!("x");
    near_same(
        &turnout_checks(true, 0.0, 500.0, &[], None, None, Some(&json!([p1, px])), None, "a1", "A"),
        &json!([warn("a1", "rail.turnout.overlap", "warning", "tu-t1-x", "A", vec![("a", json!("T1")), ("b", json!("T1"))], None)]),
        1e-9,
        "turnoutChecks without the profile, plan or speed",
    );
    // ---- turnoutSceneItems: the rails, the dashed centreline, the ticks at the toe and the frog, the label
    let sc = turnout_scene_items(Some(&json!([p1, arc1])), 1.0, &default_label);
    let items = sc.as_array().cloned().unwrap_or_default();
    assert_eq!(items.len(), 12, "six items a turnout");
    let kinds: Vec<&str> = items.iter().map(|x| x["kind"].as_str().unwrap_or("")).collect();
    assert_eq!(kinds, vec!["poly", "poly", "poly", "poly", "poly", "text", "poly", "poly", "poly", "poly", "poly", "text"]);
    let keys: Vec<Vec<String>> = items.iter().map(keys_of).collect();
    assert_eq!(keys[0], vec!["layer", "kind", "pts", "of"]);
    assert_eq!(keys[2], vec!["layer", "kind", "dashed", "pts", "of"], "the centreline is dashed");
    assert_eq!(keys[5], vec!["layer", "kind", "x", "y", "mm", "rot", "text", "align", "of"], "the label is text");
    let pts_n: Vec<Option<usize>> = items.iter().map(|x| x["pts"].as_array().map(|a| a.len())).collect();
    assert_eq!(
        pts_n,
        vec![Some(114), Some(114), Some(114), Some(2), Some(2), None, Some(114), Some(114), Some(114), Some(2), Some(2), None]
    );
    near_same(&items[0]["pts"][0], &json!({ "x": 99.77818427379836, "y": 10.682351840042688 }), 1e-9, "the first rail's first point");
    near_same(&items[1]["pts"][0], &json!({ "x": 100.22181572620164, "y": 9.317648159957312 }), 1e-9, "the second rail's first point");
    near_same(&items[2]["pts"][0], &json!({ "x": 100, "y": 10 }), 1e-9, "the centreline's first point");
    near_same(
        &items[3]["pts"],
        &json!([{ "x": 100.42407149655902, "y": 8.629092138104756 }, { "x": 99.57592850344098, "y": 11.370907861895244 }]),
        1e-9,
        "the tick across the track at the toe",
    );
    near_same(
        &items[4]["pts"],
        &json!([{ "x": 126.35245445629293, "y": 18.15176942951806 }, { "x": 125.50431146317489, "y": 20.893585153308546 }]),
        1e-9,
        "the tick at the frog",
    );
    near_same(
        &items[5],
        &json!({ "layer": "C-RAIL-TURN", "kind": "text", "x": 101.31063211654305, "y": 5.763082670727937, "mm": 2, "rot": 0.3, "text": "1:9", "align": "left", "of": "t1" }),
        1e-9,
        "the label beside the toe (the default 1:n)",
    );
    near_same(
        &items[11],
        &json!({ "layer": "C-RAIL-TURN", "kind": "text", "x": 441.31063211654305, "y": 5.763082670727937, "mm": 2, "rot": 0.3, "text": "1:9", "align": "left", "of": "arc1" }),
        1e-9,
        "the second turnout's label",
    );
    near_same(
        &items[10]["pts"],
        &json!([{ "x": 466.3524544562929, "y": 18.15176942951806 }, { "x": 465.5043114631749, "y": 20.893585153308546 }]),
        1e-9,
        "the second turnout's frog tick",
    );
    let labelled = turnout_scene_items(Some(&json!([p1])), 2.0, &|p| format!("SW {}", p["name"].as_str().unwrap_or("")));
    let last = labelled.as_array().and_then(|a| a.last()).cloned().unwrap_or(Value::Null);
    near_same(
        &last,
        &json!({ "layer": "C-RAIL-TURN", "kind": "text", "x": 102.19719273652706, "y": 2.897073203351119, "mm": 2, "rot": 0.3, "text": "SW T1", "align": "left", "of": "t1" }),
        1e-9,
        "a custom label and unitPerMm 2 (the label sits 3 mm x 2 + the gauge off the toe)",
    );
    let mut hidden = p1.clone();
    hidden["show"] = json!(false);
    near_same(
        &turnout_scene_items(Some(&json!([hidden, p5])), 1.0, &default_label),
        &json!([]),
        1e-9,
        "hidden and refused turnouts: no items",
    );
    // ---- turnoutLines3d: the rails at the profile's elevation at the stations abreast of each point
    let z_at = |sta: f64| {
        if sta < 60.0 {
            Some(0.0)
        } else if sta < 80.0 {
            Some(0.5)
        } else {
            None
        }
    };
    let lines = turnout_lines_3d(Some(&json!([p1, arc1])), &z_at);
    let lines = lines.as_array().cloned().unwrap_or_default();
    assert_eq!(lines.len(), 2, "two rails, each with more than one point");
    assert_eq!(lines[0]["id"], json!("t1"));
    let lp = lines[0]["pts"].as_array().cloned().unwrap_or_default();
    assert_eq!(lp.len(), 113, "the last station (91.29) has no elevation");
    near_same(&lp[0], &json!({ "x": 99.77818427379836, "y": 10.682351840042688, "z": 0 }), 1e-9, "the first point at z 0");
    near_same(&lp[1], &json!({ "x": 100.01023145006376, "y": 10.757784644493139, "z": 0 }), 1e-9, "the second point at z 0");
    near_same(&lp[112], &json!({ "x": 125.6417312868991, "y": 20.18042881627737, "z": 0.5 }), 1e-9, "the last point kept, at z 0.5");
    assert!(lines.iter().all(|l| l["id"] == json!("t1")), "only the first turnout (show) and its two rails");
    near_same(&turnout_lines_3d(Some(&json!([hidden, p5])), &|_| Some(0.0)), &json!([]), 1e-9, "hidden and refused: no lines");
}
