//! site3d-landscape.js (0.16.0) against the 0.16.0 JS module run under Node (`fixtures/site3d_landscape/oracle.json`
//! holds the oracle's output): the road body meshes, the hardscape meshes and ramp profiles, the retaining walls, the
//! plant protos / parts / instance sets, the instance expansion (with the railway sleepers' quaternion rotation) and
//! the pick, plus the headless half of a record's own model (`normalizeModel` / `ownProto`).

use cc_civil::js::J;
use cc_civil::site3d_landscape::*;
use serde_json::Value;
use std::sync::Arc;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/site3d_landscape/oracle.json")).expect("oracle fixture")
}

/// JSON equality ignoring object key order, numbers within a relative tolerance.
fn same(got: &Value, want: &Value, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            let tol = 1e-5 * y.abs().max(1.0);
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

fn f64s(v: &Value) -> Vec<f64> {
    v.as_array().map_or_else(Vec::new, |a| a.iter().filter_map(Value::as_f64).collect())
}
fn f32s(v: &Value) -> Vec<f32> {
    f64s(v).into_iter().map(|x| x as f32).collect()
}
fn u32s(v: &Value) -> Vec<u32> {
    v.as_array().map_or_else(Vec::new, |a| a.iter().filter_map(Value::as_u64).filter_map(|x| u32::try_from(x).ok()).collect())
}
fn owner_json(o: &Owner) -> Value {
    o.j()
}
fn owners_json(list: &[Owner]) -> Value {
    Value::Array(list.iter().map(owner_json).collect())
}
fn origin_of(v: &Value) -> (f64, f64, f64) {
    (v["x"].as_f64().unwrap_or(0.0), v["y"].as_f64().unwrap_or(0.0), v["z"].as_f64().unwrap_or(0.0))
}

/// `L = (x, y, z) => [x - origin.x, y - origin.y, (z - origin.z) * exag]`.
fn l_for(origin: (f64, f64, f64), exag: f64) -> impl Fn(f64, f64, f64) -> [f64; 3] {
    move |x, y, z| [x - origin.0, y - origin.1, (z - origin.2) * exag]
}

fn same_f32s(got: &[f32], want: &Value, path: &str) {
    let want = f64s(want);
    assert_eq!(got.len(), want.len(), "{path}: length");
    for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        let tol = 1e-5 * w.abs().max(1.0);
        assert!((f64::from(*g) - w).abs() <= tol, "{path}[{i}]: {g} vs {w}");
    }
}
fn same_f32_pair(got: &[f32], want: &[f32], path: &str) {
    assert_eq!(got.len(), want.len(), "{path}: length");
    for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        let tol = 1e-5 * f64::from(*w).abs().max(1.0);
        assert!((f64::from(*g) - f64::from(*w)).abs() <= tol, "{path}[{i}]: {g} vs {w}");
    }
}

fn same_mesh(got: &LandscapeMesh, want: &Value, path: &str) {
    same_f32s(&got.positions, &want["positions"], &format!("{path}.positions"));
    same_f32s(&got.normals, &want["normals"], &format!("{path}.normals"));
    same_f32s(&got.colors, &want["colors"], &format!("{path}.colors"));
    assert_eq!(got.indices, u32s(&want["indices"]), "{path}.indices");
    same(&owners_json(&got.owners), &want["owners"], &format!("{path}.owners"));
    assert_eq!(got.tri_owner, u32s(&want["triOwner"]), "{path}.triOwner");
}

fn same_expanded(got: &ExpandedMesh, want: &Value, path: &str) {
    same_f32s(&got.positions, &want["positions"], &format!("{path}.positions"));
    same_f32s(&got.normals, &want["normals"], &format!("{path}.normals"));
    same_f32s(&got.colors, &want["colors"], &format!("{path}.colors"));
    assert_eq!(got.indices, u32s(&want["indices"]), "{path}.indices");
    same(&owners_json(&got.owners), &want["owners"], &format!("{path}.owners"));
    assert_eq!(got.tri_owner, u32s(&want["triOwner"]), "{path}.triOwner");
}

fn same_proto(got: &Proto, want: &Value, path: &str) {
    same_f32s(&got.positions, &want["positions"], &format!("{path}.positions"));
    same_f32s(&got.normals, &want["normals"], &format!("{path}.normals"));
    assert_eq!(got.indices, u32s(&want["indices"]), "{path}.indices");
}

fn plants_of(v: &Value) -> Vec<Plant> {
    v.as_array().map_or_else(Vec::new, |a| a.iter().map(Plant::read).collect())
}

fn opts_of(v: &Value) -> PlantOpts {
    PlantOpts { max: v.get("max").and_then(Value::as_u64).map(|x| x as usize), ground_z: v.get("groundZ").and_then(Value::as_f64) }
}

#[test]
fn constants_colors_and_protos_match_the_node_oracle() {
    let f = fixture();
    let c = &f["const"];
    assert_eq!(MAX_PLANTS_3D as u64, c["maxPlants3d"].as_u64().unwrap_or(0));
    let pal = Palette::new();
    assert_eq!(LANDSCAPE_COLORS.len(), 17);
    let colors = c["colors"].as_object().expect("colors object");
    assert_eq!(colors.len(), LANDSCAPE_COLORS.len());
    for (k, v) in colors {
        assert_eq!(pal.get(k), v.as_str().unwrap_or(""), "color {k}");
    }
    for (k, v) in LANDSCAPE_COLORS {
        assert_eq!(colors.get(k).and_then(Value::as_str), Some(v), "LANDSCAPE_COLORS {k}");
    }
    // an override wins, and a missing key reads as empty
    let custom = pal.with("asphalt", "#010203");
    assert_eq!(custom.get("asphalt"), "#010203");
    assert_eq!(custom.get("no-such-color"), "");
    assert_eq!(rgb_of("#010203"), [1.0 / 255.0, 2.0 / 255.0, 3.0 / 255.0]);
    assert_eq!(rgb_of(""), [0.0, 0.0, 0.0]);
    assert_eq!(rgb_of("#zz"), [0.0, 0.0, 0.0]);

    for (shape, want) in f["protos"].as_object().expect("protos object") {
        let p = proto(shape);
        same_proto(&p, want, &format!("proto[{shape}]"));
    }
    // the cache returns the same shared shape (the JS PROTOS Map)
    let a = proto("sphere");
    let b = proto("sphere");
    assert!(Arc::ptr_eq(&a, &b));
}

#[test]
fn plant_parts_and_normalize_model_match_the_node_oracle() {
    let f = fixture();
    for t in f["parts"].as_array().expect("parts") {
        let p = Plant::read(&t["in"]);
        let got = Value::Array(plant_parts(&p).iter().map(PlantPart::j).collect());
        same(&got, &t["out"], &format!("plantParts[{}]", t["name"].as_str().unwrap_or("")));
    }
    for t in f["normalize"].as_array().expect("normalize") {
        let name = t["name"].as_str().unwrap_or("");
        let positions = f64s(&t["in"]["positions"]);
        let indices = f64s(&t["in"]["indices"]);
        let max_tris = t["in"].get("maxTris").and_then(Value::as_u64).map(|x| x as usize);
        let got = normalize_model(&positions, &indices, max_tris);
        if let Some(err) = t["out"].get("error").and_then(Value::as_str) {
            assert_eq!(got.err(), Some(err), "normalizeModel[{name}] error");
        } else {
            let p = got.unwrap_or_else(|e| panic!("normalizeModel[{name}]: {e}"));
            same_proto(&p, &t["out"], &format!("normalizeModel[{name}]"));
        }
    }
    // non-finite positions and a non-finite index fail as the JS `fin` / `Number.isInteger` checks do
    let bad = normalize_model(&[f64::NAN, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], &[0.0, 1.0, 2.0], None);
    assert_eq!(bad.err(), Some("empty"));
}

#[test]
fn road_mesh_matches_the_node_oracle() {
    let f = fixture();
    let pal = Palette::new();
    for t in f["road"].as_array().expect("road") {
        let name = t["name"].as_str().unwrap_or("");
        let origin = origin_of(&t["in"]["origin"]);
        let exag = t["in"]["exag"].as_f64().unwrap_or(1.0);
        let l = l_for(origin, exag);
        let corridors = t["in"]["corridors"].as_array().cloned().unwrap_or_default();
        let mut b = Builder::new();
        let n = road_mesh(&mut b, &corridors, &l, exag, &pal);
        assert_eq!(n as u64, t["out"]["n"].as_u64().unwrap_or(0), "roadMesh[{name}] n");
        let mesh = b.done("road", "Road");
        same_mesh(&mesh, &t["out"]["mesh"], &format!("roadMesh[{name}]"));
    }
}

#[test]
fn hard_mesh_and_ramp_profile_match_the_node_oracle() {
    let f = fixture();
    let pal = Palette::new();
    for t in f["rampProfile"].as_array().expect("rampProfile") {
        let name = t["name"].as_str().unwrap_or("");
        let len = t["in"]["len"].as_f64().unwrap_or(f64::NAN);
        let landing = t["in"]["landing"].as_f64().unwrap_or(f64::NAN);
        let lay = RampLay::read(t["in"].get("lay"));
        let prof = ramp_profile(len, &lay, landing);
        same(
            &Value::Array(prof.breaks.iter().map(|&x| cc_civil::js::jnum(x)).collect()),
            &t["out"]["breaks"],
            &format!("rampProfile[{name}].breaks"),
        );
        let probes = f64s(&t["probes"]);
        let want = f64s(&t["out"]["zAt"]);
        assert_eq!(probes.len(), want.len());
        for (i, (s, w)) in probes.iter().zip(want.iter()).enumerate() {
            let g = prof.z_at(*s);
            let tol = 1e-5 * w.abs().max(1.0);
            assert!((g - w).abs() <= tol, "rampProfile[{name}].zAt({s})[{i}]: {g} vs {w}");
        }
    }
    let plane = |x: f64, y: f64| Some(100.0 + 0.1 * x + 0.02 * y);
    let partial = |x: f64, _y: f64| if (0.0..=8.0).contains(&x) { Some(100.0 + 0.05 * x) } else { None };
    for t in f["hard"].as_array().expect("hard") {
        let name = t["name"].as_str().unwrap_or("");
        let origin = origin_of(&t["in"]["origin"]);
        let exag = t["in"]["exag"].as_f64().unwrap_or(1.0);
        let l = l_for(origin, exag);
        let hard = t["in"]["hard"].as_array().cloned().unwrap_or_default();
        let zf: Option<&dyn Fn(f64, f64) -> Option<f64>> = match t["in"]["zMode"].as_str().unwrap_or("none") {
            "plane" => Some(&plane),
            "partial" => Some(&partial),
            _ => None,
        };
        let mut b = Builder::new();
        let n = hard_mesh(&mut b, &hard, &l, exag, &pal, zf);
        assert_eq!(n as u64, t["out"]["n"].as_u64().unwrap_or(0), "hardMesh[{name}] n");
        let mesh = b.done("hardscape", "Hardscape");
        same_mesh(&mesh, &t["out"]["mesh"], &format!("hardMesh[{name}]"));
    }
}

#[test]
fn wall_mesh_matches_the_node_oracle() {
    let f = fixture();
    let pal = Palette::new();
    for t in f["walls"].as_array().expect("walls") {
        let name = t["name"].as_str().unwrap_or("");
        let origin = origin_of(&t["in"]["origin"]);
        let exag = t["in"]["exag"].as_f64().unwrap_or(1.0);
        let l = l_for(origin, exag);
        let list = t["in"]["list"].as_array().cloned().unwrap_or_default();
        let mut b = Builder::new();
        let n = wall_mesh(&mut b, &list, &l, &pal);
        assert_eq!(n as u64, t["out"]["n"].as_u64().unwrap_or(0), "wallMesh[{name}] n");
        let mesh = b.done("walls", "Walls");
        same_mesh(&mesh, &t["out"]["mesh"], &format!("wallMesh[{name}]"));
    }
}

fn instances_case(t: &Value) -> Vec<PlantSet> {
    let plants = plants_of(&t["in"]["plants"]);
    let origin = origin_of(&t["in"]["origin"]);
    let exag = t["in"]["exag"].as_f64().unwrap_or(1.0);
    let l = l_for(origin, exag);
    let res = plant_instances(&plants, &l, exag, &Palette::new(), opts_of(&t["in"]["opts"]));
    let name = t["name"].as_str().unwrap_or("");
    assert_eq!(res.count as u64, t["out"]["count"].as_u64().unwrap_or(0), "plantInstances[{name}] count");
    assert_eq!(res.cut, t["out"]["cut"].as_bool().unwrap_or(false), "plantInstances[{name}] cut");
    let sets = t["out"]["sets"].as_array().expect("sets");
    assert_eq!(res.sets.len(), sets.len(), "plantInstances[{name}] sets length");
    for (i, (got, want)) in res.sets.iter().zip(sets).enumerate() {
        let path = format!("plantInstances[{name}].sets[{i}]");
        assert_eq!(got.key, want["key"].as_str().unwrap_or(""), "{path}.key");
        assert_eq!(got.shape, want["shape"].as_str().unwrap_or(""), "{path}.shape");
        assert_eq!(got.name, want["name"].as_str().unwrap_or(""), "{path}.name");
        same_f32s(&got.at, &want["at"], &format!("{path}.at"));
        same_f32s(&got.size, &want["size"], &format!("{path}.size"));
        same_f32s(&got.colors, &want["colors"], &format!("{path}.colors"));
        same(&owners_json(&got.owners), &want["owners"], &format!("{path}.owners"));
        assert_eq!(got.inst_owner, u32s(&want["instOwner"]), "{path}.instOwner");
        assert_eq!(got.count as u64, want["count"].as_u64().unwrap_or(0), "{path}.count");
        same_proto(&got.proto, &want["proto"], &format!("{path}.proto"));
        assert!(got.rot.is_none(), "{path}.rot");
    }
    res.sets
}

#[test]
fn plant_instances_match_the_node_oracle() {
    let f = fixture();
    for t in f["instances"].as_array().expect("instances") {
        let _ = instances_case(t);
    }
}

#[test]
fn expand_instances_match_the_node_oracle() {
    let f = fixture();
    for t in f["expand"].as_array().expect("expand") {
        let name = t["name"].as_str().unwrap_or("");
        let sets = instances_case(
            f["instances"]
                .as_array()
                .expect("instances")
                .iter()
                .find(|c| {
                    c["in"]["plants"] == t["in"]["plants"] && c["in"]["opts"] == t["in"]["opts"] && c["in"]["origin"] == t["in"]["origin"]
                })
                .expect("matching instances case"),
        );
        let view_exag = t["in"]["viewExag"].as_f64().unwrap_or(1.0);
        let meshes = expand_instances(Some(view_exag), &sets);
        let want = t["out"].as_array().expect("expand out");
        assert_eq!(meshes.len(), want.len(), "expandInstances[{name}] length");
        for (i, (got, w)) in meshes.iter().zip(want).enumerate() {
            let path = format!("expandInstances[{name}][{i}]");
            assert_eq!(got.key, w["key"].as_str().unwrap_or(""), "{path}.key");
            assert_eq!(got.name, w["name"].as_str().unwrap_or(""), "{path}.name");
            same_expanded(got, w, &path);
        }
    }
    // 0.7.1 71.26: the sleepers' quaternion rotation
    let r = &f["expandRot"];
    let ri = &r["in"];
    let proto_shape = ri["shape"].as_str().unwrap_or("cone");
    let owners: Vec<Owner> = ri["owners"].as_array().map_or_else(Vec::new, |a| a.iter().map(|v| Owner::read(Some(v))).collect());
    let set = PlantSet {
        key: "sleepers".to_string(),
        shape: proto_shape.to_string(),
        name: "Sleepers".to_string(),
        at: f32s(&ri["at"]),
        size: f32s(&ri["size"]),
        colors: f32s(&ri["colors"]),
        owners,
        inst_owner: u32s(&ri["instOwner"]),
        count: ri["count"].as_u64().unwrap_or(0) as usize,
        proto: proto(proto_shape),
        rot: Some(f32s(&ri["rot"])),
    };
    let meshes = expand_instances(Some(ri["viewExag"].as_f64().unwrap_or(1.0)), &[set]);
    assert_eq!(meshes.len(), 1);
    let want = &r["out"][0];
    assert_eq!(meshes[0].key, want["key"].as_str().unwrap_or(""));
    assert_eq!(meshes[0].name, want["name"].as_str().unwrap_or(""));
    same_expanded(&meshes[0], want, "expandInstances[rot][0]");
    // no scene exaggeration: `scene.exag || 1`
    let meshes1 = expand_instances(None, &[]);
    assert!(meshes1.is_empty());
}

#[test]
fn pick_instances_match_the_node_oracle() {
    let f = fixture();
    let instances = f["instances"].as_array().expect("instances");
    for t in f["pick"].as_array().expect("pick") {
        let name = t["name"].as_str().unwrap_or("");
        let case = t["in"]["case"].as_str().unwrap_or("");
        let source = instances.iter().find(|c| c["name"].as_str() == Some(case)).expect("pick case");
        let sets = instances_case(source);
        let o = f64s(&t["in"]["o"]);
        let d = f64s(&t["in"]["d"]);
        let got = pick_instances(&sets, [o[0], o[1], o[2]], [d[0], d[1], d[2]]);
        if t["out"].is_null() {
            assert!(got.is_none(), "pickInstances[{name}] should miss");
        } else {
            let best = got.unwrap_or_else(|| panic!("pickInstances[{name}] should hit"));
            let w = &t["out"];
            let wt = w["t"].as_f64().unwrap_or(f64::NAN);
            assert!((best.t - wt).abs() <= 1e-5 * wt.abs().max(1.0), "pickInstances[{name}].t: {} vs {wt}", best.t);
            assert_eq!(best.set as u64, w["set"].as_u64().unwrap_or(0), "pickInstances[{name}].set");
            assert_eq!(best.i as u64, w["i"].as_u64().unwrap_or(0), "pickInstances[{name}].i");
            let set = &sets[best.set];
            assert_eq!(set.key, w["key"].as_str().unwrap_or(""), "pickInstances[{name}].key");
            let owner_index = set.inst_owner.get(best.i).copied().unwrap_or(0) as usize;
            let owner = set.owners.get(owner_index).map(owner_json).unwrap_or(Value::Null);
            same(&owner, &w["owner"], &format!("pickInstances[{name}].owner"));
        }
    }
}

#[test]
fn own_proto_registers_normalised_models_for_plants() {
    let tet = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let tet_idx = [0.0, 2.0, 1.0, 0.0, 1.0, 3.0, 0.0, 3.0, 2.0, 1.0, 2.0, 3.0];
    own_proto("own-test", &tet, &tet_idx);
    let norm = normalize_model(&tet, &tet_idx, None).expect("tetrahedron");
    let cached = proto("own:own-test");
    assert_eq!(*cached, norm);
    // the same lengths are a no-op (the JS sig check), even when the values changed
    let mut tet2 = tet;
    tet2[0] = 5.0;
    own_proto("own-test", &tet2, &tet_idx);
    assert_eq!(*proto("own:own-test"), norm);
    // a plant with its own model forms one part and one instance set of that model
    let plant = Plant::read(&serde_json::json!({
        "x": 1.0, "y": 2.0, "z": 10.0, "h": 2.0, "s": 1.5, "type": "tree", "form": "round", "foliage": "deciduous",
        "owner": { "kind": "ls-plant", "id": "p1", "name": "Own tree" }, "seed": "p1:0", "own": "own-test"
    }));
    assert_eq!(plant_parts(&plant)[0].shape, "own:own-test");
    let l = |x: f64, y: f64, z: f64| [x, y, z];
    let res = plant_instances(&[plant], &l, 1.0, &Palette::new(), PlantOpts::default());
    assert_eq!(res.sets.len(), 1);
    assert_eq!(res.sets[0].key, "plants-own:own-test");
    assert_eq!(res.sets[0].shape, "own:own-test");
    assert_eq!(*res.sets[0].proto, norm);
    assert_eq!(res.sets[0].count, 1);
    // an asset that does not read is left out: the cache entry is dropped and proto falls back to a cone-like unit
    own_proto("bad", &[0.0, 0.0, 0.0], &[0.0, 0.0, 0.0]);
    assert_eq!(*proto("own:bad"), *proto("cone"));
}
