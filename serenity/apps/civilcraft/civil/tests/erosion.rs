//! erosion.js (0.16.0) against the 0.16.0 JS module run under Node (`fixtures/erosion/oracle.json` holds the
//! oracle's output): the kinds, the records in a project, their quantities and the plan / schedule / CSV drawing.

use cc_civil::erosion::*;
use cc_civil::js::J;
use cc_civil::project::{Project, js_stringify};
use serde_json::{Value, json};
use std::collections::HashSet;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/erosion/oracle.json")).expect("oracle fixture")
}

/// JSON equality ignoring object key order, numbers within a relative tolerance.
fn same(got: &Value, want: &Value, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            let tol = 1e-7 * y.abs().max(1.0);
            assert!((x - y).abs() <= tol, "{path}: {x} vs {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                same(x, y, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let mut ka: Vec<&String> = a.keys().collect();
            let mut kb: Vec<&String> = b.keys().collect();
            ka.sort();
            kb.sort();
            assert_eq!(ka, kb, "{path}: keys");
            for (k, v) in a {
                same(v, &b[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

fn opt(v: Option<f64>) -> Value {
    v.map_or(Value::Null, cc_civil::js::jnum)
}

fn with_z<T>(mode: &str, f: impl FnOnce(Option<&dyn Fn(f64, f64) -> Option<f64>>) -> T) -> T {
    match mode {
        "plane" => {
            let z = |x: f64, _y: f64| Some(100.0 + 0.1 * x);
            f(Some(&z))
        }
        "grid" => {
            let z = |x: f64, y: f64| {
                if (0.0..=200.0).contains(&x) && (0.0..=160.0).contains(&y) { Some(100.0 + 0.1 * x) } else { None }
            };
            f(Some(&z))
        }
        "plane2" => {
            let z = |x: f64, y: f64| Some(100.0 + 0.05 * x + 0.02 * y);
            f(Some(&z))
        }
        _ => f(None),
    }
}

fn pts_of(v: &Value) -> Vec<(f64, f64)> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|p| (p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN)))
                .collect()
        })
        .unwrap_or_default()
}

fn kind_of(v: &Value) -> Kind {
    if let Some(s) = v.as_str() {
        kinds().into_iter().find(|k| k.id == s).unwrap_or_else(|| panic!("builtin kind {s}"))
    } else {
        clean_erosion_kind(v).expect("own kind")
    }
}

fn rec_of(v: &Value) -> Erosion {
    clean_erosion(v).expect("clean record")
}

fn at_of(v: &Value) -> (f64, f64) {
    (v["x"].as_f64().unwrap_or(f64::NAN), v["y"].as_f64().unwrap_or(f64::NAN))
}

fn words() -> Words<'static> {
    Words::from_i18n("ft")
}

#[test]
fn constants_kinds_and_cleaners_match_the_node_oracle() {
    let f = fixture();
    let c = &f["const"];
    assert_eq!(PHASES.as_slice(), serde_json::from_value::<Vec<String>>(c["phases"].clone()).unwrap_or_default().as_slice());
    assert_eq!(TYPES.as_slice(), serde_json::from_value::<Vec<String>>(c["types"].clone()).unwrap_or_default().as_slice());
    for t in TYPES {
        same(&json!(patterns(t)), &c["patterns"][t], "patterns");
    }
    assert_eq!(MAX_MEASURES as u64, c["maxMeasures"].as_u64().unwrap_or(0));
    assert_eq!(MAX_KINDS as u64, c["maxKinds"].as_u64().unwrap_or(0));
    assert_eq!(MAX_PTS as u64, c["maxPts"].as_u64().unwrap_or(0));
    assert_eq!(NUM as u64, c["num"].as_u64().unwrap_or(0));
    same(&Value::Array(kinds().iter().map(|k| k.j()).collect()), &c["kinds"], "KINDS");
    let w = words();
    assert_eq!(json!(w.head), f["words"]["head"]);
    assert_eq!(json!(w.legend()), f["words"]["legend"]);
    assert_eq!(json!(w.schedule()), f["words"]["schedule"]);
    assert_eq!(json!(w.disturbed()), f["words"]["disturbed"]);
    assert_eq!(json!(w.not_closed()), f["words"]["notClosed"]);
    assert_eq!(json!(w.len_unit), f["words"]["lenUnit"]);
    assert_eq!(json!(w.area_unit), f["words"]["areaUnit"]);
    let wm = Words::from_i18n("m");
    assert_eq!(wm.head, ["Phase", "Measure", "Count", "Length (m)", "Area (m²)", "Length is"]);
    assert_eq!(wm.area_unit, "m²");

    let clean = &f["clean"];
    for t in clean["erosion"].as_array().unwrap_or(&vec![]) {
        let got = clean_erosion(&t["in"]).map(|e| e.j()).unwrap_or(Value::Null);
        same(&got, &t["out"], "cleanErosion");
    }
    for t in clean["kind"].as_array().unwrap_or(&vec![]) {
        let got = clean_erosion_kind(&t["in"]).map(|k| k.j()).unwrap_or(Value::Null);
        same(&got, &t["out"], "cleanErosionKind");
    }
    for t in clean["place"].as_array().unwrap_or(&vec![]) {
        let got = clean_erosion_place(&t["in"]).map(|p| p.j()).unwrap_or(Value::Null);
        same(&got, &t["out"], "cleanErosionPlace");
    }
    for t in clean["kindsOf"].as_array().unwrap_or(&vec![]) {
        let state = json!({ "erosionKinds": t["erosionKinds"] });
        same(&Value::Array(kinds_of(&state).iter().map(|k| k.j()).collect()), &t["out"], "kindsOf");
    }
    for t in clean["kindById"].as_array().unwrap_or(&vec![]) {
        let state = json!({ "erosionKinds": t["erosionKinds"] });
        let id = t["id"].as_str().unwrap_or("");
        let got = kind_by_id(&state, id).map(|k| k.j()).unwrap_or(Value::Null);
        same(&got, &t["out"], "kindById");
    }
    for t in clean["kindName"].as_array().unwrap_or(&vec![]) {
        let k = kind_of(&t["kind"]);
        assert_eq!(kind_name(&k, &w), t["out"].as_str().unwrap_or(""), "kindName");
        assert_eq!(kind_tag(&k, &w), t["tag"].as_str().unwrap_or(""), "kindTag");
    }
    for t in clean["layerOf"].as_array().unwrap_or(&vec![]) {
        let state = json!({ "erosionKinds": t["erosionKinds"] });
        let k = kind_of(&t["kind"]);
        assert_eq!(layer_of(&state, &k), t["out"].as_str().unwrap_or(""), "layerOf");
    }
    for t in clean["aciOf"].as_array().unwrap_or(&vec![]) {
        let color = t["color"].as_str().unwrap_or("");
        assert_eq!(aci_of(color) as u64, t["out"].as_u64().unwrap_or(0), "aciOf {color}");
    }
    // the hand readings of the JS test
    assert_eq!(clean_erosion(&Value::Null), None);
    assert_eq!(clean_erosion(&json!({ "kind": "silt-fence" })), None);
    assert_eq!(clean_erosion(&json!({ "kind": "<b>", "geom": { "at": [0, 0] } })), None);
    let r = clean_erosion(
        &json!({ "id": "x\"", "kind": "inlet", "phase": "later", "name": "a\u{0}b".repeat(100), "geom": { "at": [1, 2], "angle": -90 } }),
    )
    .expect("cleaned");
    assert_eq!(r.id, "");
    assert_eq!(r.phase, "during");
    assert_eq!(r.name.chars().count(), 80);
    assert!(!r.name.contains('\u{0}'));
    assert!(r.on);
    match r.geom {
        Geom::At { angle, .. } => assert_eq!(angle, 270.0),
        other => panic!("not at: {other:?}"),
    }
    let k = clean_erosion_kind(&json!({ "id": "ek3", "name": " Gravel bag ", "type": "line", "color": "red;x", "pattern": "dots" }))
        .expect("kind");
    assert_eq!(k.name.as_deref(), Some("Gravel bag"));
    assert_eq!(k.color, "#6b6f76");
    assert_eq!(k.pattern, "solid");
    let st = json!({ "erosionKinds": [
        clean_erosion_kind(&json!({ "id": "ek1", "name": "Gravel bags", "type": "line", "color": "#123456", "pattern": "dash" })).unwrap().j(),
        clean_erosion_kind(&json!({ "id": "ek2", "name": "=Ø", "type": "point", "color": "#ff0000", "pattern": "box" })).unwrap().j(),
    ] });
    assert_eq!(layer_of(&st, &kind_by_id(&st, "ek1").expect("ek1")), "EC-GRAVEL-BAGS");
    assert_eq!(layer_of(&st, &kind_by_id(&st, "ek2").expect("ek2")), "EC-EK2");
    assert_eq!(layer_of(&st, &kind_by_id(&st, "silt-fence").expect("fence")), "EC-SILT-FENCE");
    let big = 4294967294.0 * 2097152.0 + 5.0;
    let n = format!("{}", big);
    assert_eq!(n.len(), 16);
    assert_eq!(clean_erosion(&json!({ "id": format!("ec{n}"), "kind": "inlet", "geom": { "at": [0, 0] } })).unwrap().id, format!("ec{n}"));
    assert_eq!(
        clean_erosion_kind(&json!({ "id": format!("ek{}", big + 1.0), "name": "x", "type": "line" })).unwrap().id,
        format!("ek{}", big + 1.0)
    );
}

#[test]
fn geometry_resolve_and_drape_match_the_node_oracle() {
    let f = fixture();
    let g = &f["geom"];
    for t in g["planLength"].as_array().unwrap_or(&vec![]) {
        let p = pts_of(&t["pts"]);
        same(&json!(plan_length(&p, t["closed"].as_bool().unwrap_or(false))), &t["out"], "planLength");
    }
    for t in g["planArea"].as_array().unwrap_or(&vec![]) {
        let p = pts_of(&t["pts"]);
        same(&json!(plan_area(&p)), &t["out"], "planArea");
    }
    for t in g["drapedLength"].as_array().unwrap_or(&vec![]) {
        let p = pts_of(&t["pts"]);
        let closed = t["closed"].as_bool().unwrap_or(false);
        let step = t["step"].as_f64().unwrap_or(1.0);
        let got = with_z(t["z"].as_str().unwrap_or("none"), |z| draped_length(&p, closed, z, step));
        same(&opt(got), &t["out"], "drapedLength");
    }
    for t in g["resolveGeom"].as_array().unwrap_or(&vec![]) {
        let state = t["state"].clone();
        let rec = rec_of(&t["rec"]);
        let got = resolve_geom(&state, &rec).map(|r| r.j()).unwrap_or(Value::Null);
        same(&got, &t["out"], "resolveGeom");
    }
    // the JS test's readings by hand
    let st = json!({
        "features": [
            { "id": "f1", "name": "Low side", "pts": [{ "x": 0, "y": 10, "z": 100 }, { "x": 30, "y": 50, "z": 112 }], "closed": false },
            { "id": "f2", "name": "Round", "pts": [{ "x": 50, "y": 50, "z": 105, "b": 1 }, { "x": 70, "y": 50, "z": 105, "b": 1 }], "closed": true }
        ],
        "parcels": [{ "id": "r1", "name": "Lot", "pts": [{ "x": 20, "y": 20 }, { "x": 60, "y": 20 }, { "x": 60, "y": 50 }, { "x": 20, "y": 50 }] }],
    });
    let rec = rec_of(&json!({ "id": "ec1", "kind": "matting", "geom": { "line": "f2", "of": "feature" } }));
    let g2 = resolve_geom(&st, &rec).expect("round");
    assert!(
        (g2.own_area.unwrap_or(f64::NAN) - std::f64::consts::PI * 100.0).abs() < 1e-9,
        "a circle of radius 10 from two arcs: π·100 exactly"
    );
    let rec = rec_of(&json!({ "id": "ec2", "kind": "limit", "geom": { "line": "r1", "of": "parcel" } }));
    let gp = resolve_geom(&st, &rec).expect("parcel");
    assert!((gp.own_area.unwrap_or(f64::NAN) - 1200.0).abs() < 1e-9, "parcel area 1,200");
    assert!(gp.closed);
}

#[test]
fn measures_match_the_node_oracle() {
    let f = fixture();
    for t in f["measure"].as_array().unwrap_or(&vec![]) {
        let state = t["state"].clone();
        let rec = rec_of(&t["rec"]);
        let kind = kind_of(&t["kind"]);
        let mode = t["z"].as_str().unwrap_or("none");
        let got = with_z(mode, |z| measure_erosion(&state, &rec, &kind, z));
        same(&got.j(), &t["out"], "measureErosion");
    }
    // the JS test's readings by hand
    let st = json!({
        "units": "ft",
        "features": [
            { "id": "f1", "name": "Low side", "pts": [{ "x": 0, "y": 10, "z": 100 }, { "x": 30, "y": 50, "z": 112 }], "closed": false },
            { "id": "f2", "name": "Round", "pts": [{ "x": 50, "y": 50, "z": 105, "b": 1 }, { "x": 70, "y": 50, "z": 105, "b": 1 }], "closed": true }
        ],
        "parcels": [{ "id": "r1", "name": "Lot", "pts": [{ "x": 20, "y": 20 }, { "x": 60, "y": 20 }, { "x": 60, "y": 50 }, { "x": 20, "y": 50 }] }],
    });
    let a = rec_of(&json!({ "id": "ec1", "kind": "silt-fence", "phase": "before", "geom": { "line": "f1", "of": "feature" } }));
    let m = with_z("grid", |z| measure_erosion(&st, &a, &kind_of(&json!("silt-fence")), z));
    assert_eq!(m.basis.as_deref(), Some("line"));
    assert!((m.length.unwrap_or(f64::NAN) - (50.0f64).hypot(12.0)).abs() < 1e-9, "√2644 = {}", m.length.unwrap_or(f64::NAN));
    let b = rec_of(&json!({ "id": "ec2", "kind": "fibre-roll", "geom": { "pts": [[50, 80], [150, 80]] } }));
    let m = with_z("grid", |z| measure_erosion(&st, &b, &kind_of(&json!("fibre-roll")), z));
    assert_eq!(m.basis.as_deref(), Some("ground"));
    assert!((m.length.unwrap_or(f64::NAN) - 100.0 * 1.01f64.sqrt()).abs() < 1e-6, "100·√1.01");
    let c = rec_of(&json!({ "id": "ec3", "kind": "fibre-roll", "geom": { "pts": [[150, 80], [300, 80]] } }));
    let m = with_z("grid", |z| measure_erosion(&st, &c, &kind_of(&json!("fibre-roll")), z));
    assert_eq!(m.basis.as_deref(), Some("plan"));
    assert!((m.length.unwrap_or(f64::NAN) - 150.0).abs() < 1e-9, "plan length 150");
    let r = rec_of(&json!({ "id": "ec4", "kind": "matting", "geom": { "line": "f2", "of": "feature" } }));
    let m = with_z("grid", |z| measure_erosion(&st, &r, &kind_of(&json!("matting")), z));
    assert!((m.area.unwrap_or(f64::NAN) - std::f64::consts::PI * 100.0).abs() < 1e-9, "π·100 exactly");
    let lod = rec_of(&json!({ "id": "ec900", "kind": "limit", "geom": { "line": "r1", "of": "parcel" } }));
    let m = with_z("grid", |z| measure_erosion(&st, &lod, &kind_of(&json!("limit")), z));
    assert!(m.closed);
    assert!((m.area.unwrap_or(f64::NAN) - 1200.0).abs() < 1e-9, "limit of disturbance on a parcel: 1,200");
}

#[test]
fn schedules_and_csv_match_the_node_oracle() {
    let f = fixture();
    let w = words();
    for t in f["schedule"].as_array().unwrap_or(&vec![]) {
        let state = t["state"].clone();
        let mode = t["z"].as_str().unwrap_or("none");
        let name = t["name"].as_str().unwrap_or("");
        let sched = with_z(mode, |z| erosion_schedule(&state, z));
        same(&sched.j(), &t["sched"], &format!("{name} schedule"));
        let rows = schedule_rows(&sched, &w);
        same(&serde_json::to_value(&rows).unwrap_or(Value::Null), &t["rows"], &format!("{name} rows"));
        assert_eq!(disturbed_text(&sched, &w), t["disturbedText"].as_str().unwrap_or(""), "{name} disturbedText");
        assert_eq!(schedule_csv(&sched, &w), t["csv"].as_str().unwrap_or(""), "{name} csv");
    }
    // the JS test's readings by hand: the site's rows and the csv
    let site = f["schedule"].as_array().unwrap_or(&vec![]).iter().find(|t| t["name"] == "site").cloned().unwrap_or(Value::Null);
    let csv = site["csv"].as_str().unwrap_or("");
    assert!(csv.starts_with("Phase,Measure,Count,"), "the csv header");
    assert!(csv.contains(&format!("Before construction,Silt fence,1,{:.2},", (50.0f64).hypot(12.0))), "silt fence row");
    assert!(csv.contains("Inlet protection,3,,,"), "inlet row");
    let closed =
        f["schedule"].as_array().unwrap_or(&vec![]).iter().find(|t| t["name"] == "site_lod_closed").cloned().unwrap_or(Value::Null);
    assert!(closed["csv"].as_str().unwrap_or("").contains("Total disturbed area,,,1250.00,"), "closed limit 1,200 + 50");
    let gone = f["schedule"].as_array().unwrap_or(&vec![]).iter().find(|t| t["name"] == "site_gone_open").cloned().unwrap_or(Value::Null);
    let sched = with_z(gone["z"].as_str().unwrap_or("grid"), |z| erosion_schedule(&gone["state"], z));
    let berm = sched.rows.iter().find(|r| r.kind == "berm");
    assert_eq!(berm.map(|r| (r.count, r.problems)), Some((0, 1)), "a deleted line is reported, not counted");
    let open = sched.items.iter().find(|(_, m)| m.problem.as_deref() == Some("open"));
    assert!(open.is_some(), "an area on an open line holds no area");
}

#[test]
fn drawing_plan_items_match_the_node_oracle() {
    let f = fixture();
    let w = words();
    let d = &f["draw"];
    for t in d["linePattern"].as_array().unwrap_or(&vec![]) {
        let p = pts_of(&t["pts"]);
        let got = line_pattern(
            t["layer"].as_str().unwrap_or(""),
            &p,
            t["closed"].as_bool().unwrap_or(false),
            t["pattern"].as_str().unwrap_or(""),
            t["tag"].as_str().unwrap_or(""),
            t["u"].as_f64().unwrap_or(1.0),
        );
        same(&Value::Array(got), &t["out"], "linePattern");
    }
    for t in d["pointSymbol"].as_array().unwrap_or(&vec![]) {
        let k = kind_of(&t["kind"]);
        let got = point_symbol(
            "EC-TEST",
            at_of(&t["at"]),
            t["angle"].as_f64().unwrap_or(0.0),
            &k,
            t["tag"].as_str().unwrap_or(""),
            t["u"].as_f64().unwrap_or(1.0),
        );
        same(&Value::Array(got), &t["out"], "pointSymbol");
    }
    for t in d["areaFill"].as_array().unwrap_or(&vec![]) {
        let p = pts_of(&t["pts"]);
        let got = area_fill(t["layer"].as_str().unwrap_or(""), &p, t["pattern"].as_str().unwrap_or(""), t["u"].as_f64().unwrap_or(1.0));
        same(&Value::Array(got), &t["out"], "areaFill");
    }
    // the huge area and very long line thin their pattern (the JS test's bounds)
    let huge = area_fill("EC-SEEDING", &[(0.0, 0.0), (1e5, 0.0), (1e5, 1e5), (0.0, 1e5)], "dots", 0.01);
    assert!(huge.len() > 100 && huge.len() <= 9000, "a huge area thins its pattern: {}", huge.len());
    let long = line_pattern("EC-X", &[(0.0, 0.0), (1e7, 0.0)], false, "ticks", "SF", 0.001);
    assert!(long.len() < 4300, "a very long line thins its ticks: {}", long.len());
    for t in d["drawMeasure"].as_array().unwrap_or(&vec![]) {
        let state = t["state"].clone();
        let idx = t["index"].as_u64().unwrap_or(0) as usize;
        let rec = state["erosion"].get(idx).map(rec_of).expect("record");
        let kind = kind_of(&t["kind"]);
        let g = resolve_geom(&state, &rec).expect("resolved");
        let got = draw_measure(&layer_of(&state, &kind), &rec, &kind, &g, t["tag"].as_str().unwrap_or(""), t["u"].as_f64().unwrap_or(1.0));
        same(&Value::Array(got), &t["out"], "drawMeasure");
    }
    for t in d["erosionItems"].as_array().unwrap_or(&vec![]) {
        let state = t["state"].clone();
        let got = erosion_items(&state, t["mm"].as_f64().unwrap_or(1.0), t["phase"].as_str().unwrap_or(""), &w);
        same(&Value::Array(got), &t["out"], "erosionItems");
    }
    for t in d["legendItems"].as_array().unwrap_or(&vec![]) {
        let state = t["state"].clone();
        let ids: HashSet<String> =
            t["ids"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
        let got = legend_items(&state, &ids, at_of(&t["at"]), t["mm"].as_f64().unwrap_or(1.0), &w);
        same(&got, &t["out"], "legendItems");
    }
    for t in d["scheduleItems"].as_array().unwrap_or(&vec![]) {
        let state = t["state"].clone();
        let sched = with_z(t["z"].as_str().unwrap_or("none"), |z| erosion_schedule(&state, z));
        let got = schedule_items(&sched, at_of(&t["at"]), t["mm"].as_f64().unwrap_or(1.0), &w);
        same(&got, &t["out"], "scheduleItems");
    }
    // the JS test's readings by hand: one EC- layer a kind, plain finite lines and text, the SF tag, the phase filter
    let site = f["schedule"].as_array().unwrap_or(&vec![]).iter().find(|t| t["name"] == "site").cloned().unwrap_or(Value::Null);
    let state = site["state"].clone();
    let items = erosion_items(&state, 1.0, "", &w);
    let layers: HashSet<String> = items.iter().filter_map(|i| i.get("layer").and_then(Value::as_str)).map(str::to_string).collect();
    for l in ["EC-SILT-FENCE", "EC-FIBRE-ROLL", "EC-SEEDING", "EC-INLET", "EC-ENTRANCE"] {
        assert!(layers.contains(l), "layer {l} present");
    }
    assert!(items.iter().any(|i| i["layer"] == "EC-SILT-FENCE" && i["kind"] == "text" && i["text"] == "SF"), "the silt fence carries SF");
    let before = erosion_items(&state, 1.0, "before", &w);
    assert!(!before.iter().any(|i| i["layer"] == "EC-INLET" || i["layer"] == "EC-SEEDING"), "the phase filter leaves the other phases out");
    for i in &items {
        if i["kind"] == "poly" {
            assert!(i["pts"].as_array().is_some_and(|a| a.iter().all(|q| q["x"].is_number() && q["y"].is_number())), "plain finite poly");
        } else {
            assert_eq!(i["kind"], "text", "only plain lines and text");
            assert!(i["x"].is_number() && i["y"].is_number() && i["text"].is_string(), "finite text");
        }
    }
}

#[test]
fn project_file_round_trip_keeps_measures_kinds_and_places() {
    let f = fixture();
    let own = f["schedule"].as_array().unwrap_or(&vec![]).iter().find(|t| t["name"] == "own").cloned().unwrap_or(Value::Null);
    let src = own["state"].clone();
    // a project made from the own-kind state: save it, open it, compare the three keys
    let mut pr = Project::new();
    if let Some(m) = pr.state.as_object_mut() {
        for k in ["units", "features", "parcels", "pads", "erosion", "erosionKinds", "erosionPlace"] {
            if let Some(v) = src.get(k) {
                m.insert(k.to_string(), v.clone());
            }
        }
    }
    let file = pr.to_json();
    let (back, _notes) = Project::from_json(&file).expect("project opens");
    same(back.state.get("erosion").unwrap_or(&Value::Null), &src["erosion"], "erosion kept");
    same(back.state.get("erosionKinds").unwrap_or(&Value::Null), &src["erosionKinds"], "erosionKinds kept");
    same(back.state.get("erosionPlace").unwrap_or(&Value::Null), &src["erosionPlace"], "erosionPlace kept");
    let max_id = src["erosion"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x["id"].as_str())
                .map(|s| s.trim_start_matches('e').trim_start_matches('c').parse::<f64>().unwrap_or(0.0))
                .fold(0.0, f64::max)
        })
        .unwrap_or(0.0);
    assert!(back.state["seq"].as_f64().unwrap_or(0.0) > max_id, "new ids come after the file's");
    // a repeated id is given a new one
    let mut dupfile = file.clone();
    let first = file["erosion"][0].clone();
    if let Some(o) = dupfile.as_object_mut() {
        o.insert("erosion".into(), json!([first.clone(), first]));
    }
    let (dup, _) = Project::from_json(&dupfile).expect("dup opens");
    let arr = dup.state["erosion"].as_array().cloned().unwrap_or_default();
    assert_eq!(arr.len(), 2);
    assert_ne!(arr[0]["id"], arr[1]["id"], "a repeated id is given a new one");
    assert!(arr[0]["id"].as_str().is_some_and(|s| s.starts_with("ec")), "the kept id is ec<n>");
    assert!(arr[1]["id"].as_str().is_some_and(|s| s.starts_with("ec") && s != arr[0]["id"].as_str().unwrap_or("")), "the new id is ec<n>");
    // a project without measures writes none of the keys and opens with none
    let old = Project::new().to_json();
    for k in ["erosion", "erosionKinds", "erosionPlace"] {
        assert!(old.get(k).is_none(), "a project without measures writes no {k}");
    }
    let (opened, _) = Project::from_json(&old).expect("old opens");
    for k in ["erosion", "erosionKinds", "erosionPlace"] {
        assert!(opened.state.get(k).is_none(), "and opens with no {k}");
    }
    // the file's own json text is stable through a save
    let (again, _) = Project::from_json(&back.to_json()).expect("again");
    let a = js_stringify(&back.to_json());
    let b = js_stringify(&again.to_json());
    assert_eq!(a, b, "a saved project with measures saves the same again");
}

#[test]
fn project_ground_methods_match_the_direct_functions() {
    let f = fixture();
    let own = f["schedule"].as_array().unwrap_or(&vec![]).iter().find(|t| t["name"] == "site_clean").cloned().unwrap_or(Value::Null);
    let state = own["state"].clone();
    let mut pr = Project::new();
    if let Some(m) = pr.state.as_object_mut() {
        for k in ["units", "features", "parcels", "pads", "erosion", "erosionKinds", "erosionPlace"] {
            if let Some(v) = state.get(k) {
                m.insert(k.to_string(), v.clone());
            }
        }
    }
    // no points / grading: groundOf(project) is null, so the schedule falls back to plan lengths like zAt null
    let direct = erosion_schedule(&pr.state, None);
    let via = pr.erosion_schedule();
    same(&via.j(), &direct.j(), "erosion_schedule");
    let w = words();
    same(&Value::Array(pr.erosion_items(1.0, "", &w)), &Value::Array(direct_items(&state, &w)), "erosion_items");
}

fn direct_items(state: &Value, w: &Words) -> Vec<Value> {
    erosion_items(state, 1.0, "", w)
}
