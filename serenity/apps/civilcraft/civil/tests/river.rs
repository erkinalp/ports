//! river.js (0.16.0) against the 0.16.0 JS module run under Node (`fixtures/river/scenario.json` holds the inputs,
//! `fixtures/river/oracle.json` the oracle's output): the river model clean-up, the structures data model, sections cut
//! from the terrain, reach lengths, flow changes, n zones, ineffective areas and levees, and `check`.

use cc_civil::geo::P2;
use cc_civil::js::J;
use cc_civil::river::*;
use cc_civil::tin::Surface;
use serde_json::{Value, json};

fn fixture() -> (Value, Value) {
    let sc: Value = serde_json::from_str(include_str!("fixtures/river/scenario.json")).expect("scenario fixture");
    let or: Value = serde_json::from_str(include_str!("fixtures/river/oracle.json")).expect("oracle fixture");
    (sc, or)
}

/// JSON equality ignoring object key order, numbers within a relative tolerance.
fn same(got: &Value, want: &Value, path: &str) {
    match (got, want) {
        (Value::Null, Value::Null) => {}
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

fn pairs<'a>(sc: &'a Value, or: &'a Value, key: &str) -> Vec<(&'a Value, &'a Value)> {
    let s = sc.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let o = or.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    assert_eq!(s.len(), o.len(), "{key}: case count");
    s.iter().zip(o).collect()
}

fn p2s(v: &Value) -> Vec<P2> {
    v.as_array()
        .map(|a| a.iter().filter_map(|p| Some(P2 { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()? })).collect())
        .unwrap_or_default()
}

fn f64s(v: &Value) -> Vec<f64> {
    v.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}

/// A `cc_civil::tin::Surface` built from a scenario surface spec (a grid with the z function, or a mesh).
fn build_surface(spec: &Value) -> Surface {
    let ox = spec.get("ox").and_then(Value::as_f64).unwrap_or(0.0);
    let oy = spec.get("oy").and_then(Value::as_f64).unwrap_or(0.0);
    if spec.get("kind").and_then(Value::as_str) == Some("grid") {
        let x0 = spec["x0"].as_f64().unwrap_or(0.0);
        let x1 = spec["x1"].as_f64().unwrap_or(0.0);
        let y0 = spec["y0"].as_f64().unwrap_or(0.0);
        let y1 = spec["y1"].as_f64().unwrap_or(0.0);
        let step = spec["step"].as_f64().unwrap_or(0.0);
        let nx = ((x1 - x0) / step).round() as usize + 1;
        let ny = ((y1 - y0) / step).round() as usize + 1;
        let (mut x, mut y, mut z) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..nx {
            for j in 0..ny {
                let px = x0 + i as f64 * step;
                let py = y0 + j as f64 * step;
                let pz = match spec.get("z").and_then(Value::as_str) {
                    Some("valley") => 101.0 - 0.001 * px + 0.05 * py.abs(),
                    Some("plane") => 100.0 + 0.01 * px + 0.02 * py,
                    _ => 0.0,
                };
                x.push(px);
                y.push(py);
                z.push(pz);
            }
        }
        let mut tris = Vec::new();
        for i in 0..nx.saturating_sub(1) {
            for j in 0..ny.saturating_sub(1) {
                let a = (i * ny + j) as u32;
                let b = ((i + 1) * ny + j) as u32;
                let c = (i * ny + j + 1) as u32;
                let d = ((i + 1) * ny + j + 1) as u32;
                tris.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
        Surface::new(x, y, z, tris, ox, oy)
    } else {
        let x = f64s(&spec["X"]);
        let y = f64s(&spec["Y"]);
        let z = f64s(&spec["Z"]);
        let tris: Vec<u32> =
            spec["tris"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as u32)).collect()).unwrap_or_default();
        Surface::new(x, y, z, tris, ox, oy)
    }
}

fn surfaces(sc: &Value) -> Vec<(String, Surface)> {
    sc.get("surfaces")
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, v)| (k.clone(), build_surface(v))).collect())
        .unwrap_or_default()
}

fn surface_of<'a>(list: &'a [(String, Surface)], name: &str) -> &'a Surface {
    &list.iter().find(|(n, _)| n == name).expect("surface in scenario").1
}

#[test]
fn constants_and_defaults_match_the_node_oracle() {
    let (_, or) = fixture();
    let c = &or["const"];
    assert_eq!(MAX_SECTIONS as u64, c["maxSections"].as_u64().unwrap_or(0));
    assert_eq!(MAX_POINTS as u64, c["maxPoints"].as_u64().unwrap_or(0));
    assert_eq!(MAX_PROFILES as u64, c["maxProfiles"].as_u64().unwrap_or(0));
    assert_eq!(MAX_CHANGES as u64, c["maxChanges"].as_u64().unwrap_or(0));
    let bt: Vec<String> = serde_json::from_value(c["boundaryTypes"].clone()).unwrap_or_default();
    assert_eq!(bt.iter().map(String::as_str).collect::<Vec<_>>(), BOUNDARY_TYPES.to_vec());
    for u in ["m", "ft"] {
        same(&unit_const(u).j(), &c["unitConst"][u], &format!("const/unitConst/{u}"));
        same(&river_defaults(u).j(), &c["defaults"][u], &format!("const/defaults/{u}"));
    }
}

#[test]
fn clean_river_matches_the_node_oracle() {
    let (sc, or) = fixture();
    let mut n = 0;
    for (s, o) in pairs(&sc, &or, "clean") {
        let name = s["name"].as_str().unwrap_or("");
        assert_eq!(name, o["name"].as_str().unwrap_or(""), "case name");
        let got = clean_river(Some(&s["in"]));
        match (got, o["out"].is_null()) {
            (None, true) => {}
            (Some(g), false) => same(&g.j(), &o["out"], &format!("clean/{name}")),
            (None, false) => panic!("clean/{name}: got null"),
            (Some(g), true) => panic!("clean/{name}: got {} want null", g.j()),
        }
        n += 1;
    }
    assert!(n >= 10, "cases: {n}");
}

#[test]
fn structures_and_new_river_match_the_node_oracle() {
    let (sc, or) = fixture();
    for (s, o) in pairs(&sc, &or, "structures") {
        let name = s["name"].as_str().unwrap_or("");
        let units = s["units"].as_str().unwrap_or("m");
        let got: Vec<Value> = clean_structures(Some(&s["in"]), units).iter().map(J::j).collect();
        same(&Value::Array(got), &o["out"], &format!("structures/{name}"));
    }
    for (s, o) in pairs(&sc, &or, "newRiver") {
        let name = s["name"].as_str().unwrap_or("");
        let args = &s["args"];
        let id = args.get("id").and_then(Value::as_str);
        let nm = args.get("name").and_then(Value::as_str);
        let units = args.get("units").and_then(Value::as_str);
        let cl = p2s(args.get("centreline").unwrap_or(&Value::Null));
        let got = new_river(id, nm, units, &cl);
        same(&got.j(), &o["out"], &format!("newRiver/{name}"));
    }
}

#[test]
fn stations_and_sections_match_the_node_oracle() {
    let (sc, or) = fixture();
    for (s, o) in pairs(&sc, &or, "station") {
        let name = s["name"].as_str().unwrap_or("");
        let cl = p2s(&s["centreline"]);
        let p = P2 { x: s["p"]["x"].as_f64().unwrap_or(f64::NAN), y: s["p"]["y"].as_f64().unwrap_or(f64::NAN) };
        let got = river_station(&cl, p).map(|r| r.j());
        match (got, o["out"].is_null()) {
            (None, true) => {}
            (Some(g), false) => same(&g, &o["out"], &format!("station/{name}")),
            (None, false) => panic!("station/{name}: got null"),
            (Some(g), true) => panic!("station/{name}: got {g} want null"),
        }
    }
    let surfs = surfaces(&sc);
    for (s, o) in pairs(&sc, &or, "sectionFromLine") {
        let name = s["name"].as_str().unwrap_or("");
        let sf = surface_of(&surfs, s["surface"].as_str().unwrap_or(""));
        let cl = p2s(&s["centreline"]);
        let cut = p2s(&s["cut"]);
        let got = section_from_line(sf, &cl, &cut, Some(&s["opts"])).map(|x| x.j());
        match (got, o["out"].is_null()) {
            (None, true) => {}
            (Some(g), false) => same(&g, &o["out"], &format!("sectionFromLine/{name}")),
            (None, false) => panic!("sectionFromLine/{name}: got null"),
            (Some(g), true) => panic!("sectionFromLine/{name}: got {g} want null"),
        }
    }
    for (s, o) in pairs(&sc, &or, "sectionsAlong") {
        let name = s["name"].as_str().unwrap_or("");
        let sf = surface_of(&surfs, s["surface"].as_str().unwrap_or(""));
        let cl = p2s(&s["centreline"]);
        let got: Vec<Value> = sections_along(sf, &cl, Some(&s["opts"])).iter().map(J::j).collect();
        same(&Value::Array(got), &o["out"], &format!("sectionsAlong/{name}"));
    }
}

fn profile_of(v: &Value) -> Profile {
    let changes = v
        .get("changes")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|c| Some(Change { rs: c.get("rs")?.as_f64()?, q: c.get("q")?.as_f64()? })).collect())
        .unwrap_or_default();
    Profile { name: String::new(), q: v.get("q").and_then(Value::as_f64).unwrap_or(f64::NAN), changes, down: None, up: None }
}

fn section_from_raw(v: &Value) -> Section {
    let raw = json!({ "sections": [v.clone()] });
    clean_river(Some(&raw)).expect("cleaned model").sections.into_iter().next().expect("one section")
}

#[test]
fn ordered_reach_flow_zones_and_ineffective_match_the_node_oracle() {
    let (sc, or) = fixture();
    for (s, o) in pairs(&sc, &or, "ordered") {
        let name = s["name"].as_str().unwrap_or("");
        let m = clean_river(Some(&s["model"])).expect("model");
        let got: Vec<Value> = ordered(&m).iter().map(|x| x.j()).collect();
        same(&Value::Array(got), &o["out"], &format!("ordered/{name}"));
    }
    for (s, o) in pairs(&sc, &or, "setReachLengths") {
        let name = s["name"].as_str().unwrap_or("");
        let mut m = clean_river(Some(&s["model"])).expect("model");
        set_reach_lengths(&mut m);
        same(&m.j(), &o["out"], &format!("setReachLengths/{name}"));
    }
    for (s, o) in pairs(&sc, &or, "flowAt") {
        let name = s["name"].as_str().unwrap_or("");
        let p = profile_of(&s["profile"]);
        let rs = s["rs"].as_f64().unwrap_or(f64::NAN);
        same(&json!(flow_at(&p, rs)), &o["out"], &format!("flowAt/{name}"));
    }
    for (s, o) in pairs(&sc, &or, "nZonesFor") {
        let name = s["name"].as_str().unwrap_or("");
        let sec = section_from_raw(&s["section"]);
        let got: Vec<Value> = n_zones_for(&sec).iter().map(J::j).collect();
        same(&Value::Array(got), &o["out"], &format!("nZonesFor/{name}"));
    }
    for (s, o) in pairs(&sc, &or, "ineffectiveOf") {
        let name = s["name"].as_str().unwrap_or("");
        let sec = section_from_raw(&s["section"]);
        let got: Vec<Value> = ineffective_of(&sec).iter().map(J::j).collect();
        same(&Value::Array(got), &o["out"], &format!("ineffectiveOf/{name}"));
    }
}

#[test]
fn check_matches_the_node_oracle() {
    let (sc, or) = fixture();
    for (s, o) in pairs(&sc, &or, "check") {
        let name = s["name"].as_str().unwrap_or("");
        let m = clean_river(Some(&s["model"]));
        let got: Vec<Value> = check(m.as_ref()).iter().map(J::j).collect();
        same(&Value::Array(got), &o["out"], &format!("check/{name}"));
    }
}
