//! Oracle from node with app/render/pt-pack.js (packScene) and app/render/materials.js at modelcraft-v0.14.0: two-level
//! instancing with a shared geometry, one level, section clip, an image layer, a node material with baked layers
//! (emissive triangles two-level), no ground/bounds, two-point camera + camera1, and elements/lightMix/denoise/caustics.
use cc_m3d::materials::{MaterialEntry, MaterialLayers, set_document_materials};
use cc_m3d::pt_pack::{CamPair, GeometryData, Lamp, PackSceneOut, Plane, SceneBounds, SceneIn, SceneItem, SceneOpts, pack_scene};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

const ORACLE: &str = r###"{"two_level": {"header": 1819699652, "tris": 1996903858, "attrs": 3829795644, "nodes": 372553413, "mats": 3520216653, "ldat": 347736089, "textures": 3961989292, "counts": {"tris": 5, "nodes": 4, "instances": 4, "mats": 4, "lights": 3, "bounded": 1, "triLights": 0, "portals": 1, "textures": 1}, "keys": ["__ground", "#ff0000", "mat:brick-red", "#00ff00"], "maxBounces": 12, "bounds": {"c": [0.5, 0, 1], "R": 2.0615528128088303}, "flags": 3, "w": 4, "h": 3, "twoLevel": true, "caustics": false, "causticPaths": 0, "groups": [{"key": "sky", "kind": "sky"}, {"key": "sun", "kind": "sun"}, {"key": "lamp:p", "kind": "lamp", "name": "p"}], "auxStride": 0, "objOfId": [0, 1, 2, -2], "notes": [], "lens": {"tris": 60, "attrs": 80, "nodes": 128, "mats": 320, "ldat": 88, "textures": 1048576}}, "one_level": {"header": 2581472295, "tris": 645552772, "attrs": 1187687124, "nodes": 3619654024, "mats": 3520216653, "ldat": 347736089, "textures": 3961989292, "counts": {"tris": 7, "nodes": 1, "instances": 0, "mats": 4, "lights": 3, "bounded": 1, "triLights": 0, "portals": 1, "textures": 1}, "keys": ["__ground", "#ff0000", "mat:brick-red", "#00ff00"], "maxBounces": 12, "bounds": {"c": [0.5, 0, 1], "R": 2.0615528128088303}, "flags": 3, "w": 4, "h": 3, "twoLevel": false, "caustics": false, "causticPaths": 0, "groups": [{"key": "sky", "kind": "sky"}, {"key": "sun", "kind": "sun"}, {"key": "lamp:p", "kind": "lamp", "name": "p"}], "auxStride": 0, "objOfId": null, "notes": [], "lens": {"tris": 84, "attrs": 112, "nodes": 16, "mats": 320, "ldat": 88, "textures": 1048576}}, "clip": {"header": 2581472295, "tris": 645552772, "attrs": 1187687124, "nodes": 3619654024, "mats": 3520216653, "ldat": 347736089, "textures": 3961989292, "counts": {"tris": 7, "nodes": 1, "instances": 0, "mats": 4, "lights": 3, "bounded": 1, "triLights": 0, "portals": 1, "textures": 1}, "keys": ["__ground", "#ff0000", "mat:brick-red", "#00ff00"], "maxBounces": 12, "bounds": {"c": [0.5, 0, 1], "R": 2.0615528128088303}, "flags": 3, "w": 4, "h": 3, "twoLevel": false, "caustics": false, "causticPaths": 0, "groups": [{"key": "sky", "kind": "sky"}, {"key": "sun", "kind": "sun"}, {"key": "lamp:p", "kind": "lamp", "name": "p"}], "auxStride": 0, "objOfId": null, "notes": [], "lens": {"tris": 84, "attrs": 112, "nodes": 16, "mats": 320, "ldat": 88, "textures": 1048576}}, "img_layer": {"header": 1799226766, "tris": 551553538, "attrs": 3829795644, "nodes": 2144279806, "mats": 1879089402, "ldat": 3707299220, "textures": 1512216301, "counts": {"tris": 5, "nodes": 1, "instances": 0, "mats": 3, "lights": 3, "bounded": 1, "triLights": 0, "portals": 0, "textures": 1}, "keys": ["__ground", "img:photo#a1b2c3", "#ffffff"], "maxBounces": 8, "bounds": {"c": [0.5, 0, 1], "R": 2.0615528128088303}, "flags": 2, "w": 4, "h": 3, "twoLevel": false, "caustics": false, "causticPaths": 0, "groups": [{"key": "sky", "kind": "sky"}, {"key": "sun", "kind": "sun"}, {"key": "lamp:p", "kind": "lamp", "name": "p"}], "auxStride": 0, "objOfId": null, "notes": [], "lens": {"tris": 60, "attrs": 80, "nodes": 16, "mats": 240, "ldat": 76, "textures": 1048576}}, "emissive_layers": {"header": 2328992101, "tris": 1064358403, "attrs": 2115763364, "nodes": 48846738, "mats": 3886306028, "ldat": 3707299220, "textures": 3816315493, "counts": {"tris": 7, "nodes": 4, "instances": 3, "mats": 3, "lights": 3, "bounded": 1, "triLights": 0, "portals": 0, "textures": 2}, "keys": ["__ground", "mat:nodeEmis", "#ffffff"], "maxBounces": 8, "bounds": {"c": [0.5, 0, 1], "R": 2.0615528128088303}, "flags": 2, "w": 4, "h": 3, "twoLevel": true, "caustics": false, "causticPaths": 0, "groups": [{"key": "sky", "kind": "sky"}, {"key": "sun", "kind": "sun"}, {"key": "lamp:p", "kind": "lamp", "name": "p"}], "auxStride": 0, "objOfId": [-1, 2, -2], "notes": [], "lens": {"tris": 84, "attrs": 112, "nodes": 112, "mats": 240, "ldat": 76, "textures": 2097152}}, "noground": {"header": 2395857964, "tris": 437758564, "attrs": 3987279188, "nodes": 773183068, "mats": 2251371336, "ldat": 4215074545, "textures": 1415355845, "counts": {"tris": 1, "nodes": 1, "instances": 0, "mats": 2, "lights": 1, "bounded": 0, "triLights": 0, "portals": 0, "textures": 0}, "keys": ["__ground", "#ffffff"], "maxBounces": 8, "bounds": {"c": [0, 0, 0], "R": 5}, "flags": 4, "w": 2, "h": 2, "twoLevel": false, "caustics": false, "causticPaths": 0, "groups": [{"key": "sky", "kind": "sky"}], "auxStride": 0, "objOfId": null, "notes": [], "lens": {"tris": 12, "attrs": 16, "nodes": 16, "mats": 160, "ldat": 36, "textures": 1048576}}, "twopoint": {"header": 623928555, "tris": 1962083278, "attrs": 3829795644, "nodes": 2756933857, "mats": 3520216653, "ldat": 1095501564, "textures": 3961989292, "counts": {"tris": 5, "nodes": 4, "instances": 4, "mats": 4, "lights": 1, "bounded": 0, "triLights": 0, "portals": 1, "textures": 1}, "keys": ["__ground", "#ff0000", "mat:brick-red", "#00ff00"], "maxBounces": 12, "bounds": {"c": [0, 0, 0], "R": 5}, "flags": 7, "w": 4, "h": 3, "twoLevel": true, "caustics": false, "causticPaths": 0, "groups": [{"key": "sky", "kind": "sky"}], "auxStride": 0, "objOfId": [0, 1, 2, -2], "notes": [], "lens": {"tris": 60, "attrs": 80, "nodes": 128, "mats": 320, "ldat": 48, "textures": 1048576}}, "denoise_elems": {"header": 1707073548, "tris": 551553538, "attrs": 3829795644, "nodes": 2144279806, "mats": 1415357898, "ldat": 3707299220, "textures": 1415355845, "counts": {"tris": 5, "nodes": 1, "instances": 0, "mats": 3, "lights": 3, "bounded": 1, "triLights": 0, "portals": 0, "textures": 0}, "keys": ["__ground", "#ff0000", "img:pic"], "maxBounces": 8, "bounds": {"c": [0.5, 0, 1], "R": 2.0615528128088303}, "flags": 0, "w": 4, "h": 3, "twoLevel": false, "caustics": false, "causticPaths": 0, "groups": [{"key": "sky", "kind": "sky"}, {"key": "sun", "kind": "sun"}, {"key": "lamp:p", "kind": "lamp", "name": "p"}], "auxStride": 13, "objOfId": null, "notes": [], "lens": {"tris": 60, "attrs": 80, "nodes": 16, "mats": 240, "ldat": 76, "textures": 1048576}}}"###;

fn hash(bytes: &[u8]) -> u64 {
    let mut h: u32 = 2166136261;
    for &b in bytes {
        h = (h ^ u32::from(b)).wrapping_mul(16777619);
    }
    u64::from(h)
}
fn h_u32(v: &[u32]) -> u64 {
    let mut b = Vec::with_capacity(v.len() * 4);
    for x in v {
        b.extend_from_slice(&x.to_le_bytes());
    }
    hash(&b)
}
fn h_f32(v: &[f32]) -> u64 {
    let mut b = Vec::with_capacity(v.len() * 4);
    for x in v {
        b.extend_from_slice(&x.to_le_bytes());
    }
    hash(&b)
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * (1.0 + b.abs())
}
fn g1() -> GeometryData {
    GeometryData {
        pos: vec![-0.5, -0.5, 0.0, 0.5, -0.5, 0.0, 0.5, 0.5, 0.0, -0.5, 0.5, 0.0],
        nor: vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
        uv: vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0],
        index: vec![0, 1, 2, 0, 2, 3],
        draw_start: 0,
        draw_count: None,
    }
}
fn g2() -> GeometryData {
    GeometryData {
        pos: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        nor: Vec::new(),
        uv: Vec::new(),
        index: Vec::new(),
        draw_start: 0,
        draw_count: None,
    }
}
fn m1() -> [f64; 16] {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
}
fn m2() -> [f64; 16] {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 2.0, 0.0, 0.0, 1.0]
}
fn cam() -> CamPair {
    CamPair {
        world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -5.0, 2.0, 1.0],
        proj: [0.9, 0.0, 0.0, 0.0, 0.0, 1.2, 0.0, 0.0, 0.0, 0.0, -1.002002002002002, -1.0, 0.0, 0.0, -0.20020020020020018, 0.0],
    }
}
fn cam1() -> CamPair {
    CamPair {
        world: [0.9, 0.1, 0.0, 0.0, -0.1, 0.9, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, -5.0, 2.0, 1.0],
        proj: [0.9, 0.0, 0.0, 0.0, 0.0, 1.2, 0.0, 0.0, 0.0, 0.0, -1.002002002002002, -1.0, 0.0, 0.0, -0.20020020020020018, 0.0],
    }
}
fn lamp_p() -> Lamp {
    Lamp {
        kind: "point".into(),
        p: [1.0, -1.0, 3.0],
        size: Some([0.3, 0.3]),
        color: Some("#ffe0c0".into()),
        lumens: 900.0,
        dir: Some([0.0, 0.0, -1.0]),
        angle: 0.0,
        ies: None,
        name: "p".into(),
        on: true,
    }
}
fn base_items() -> Vec<SceneItem> {
    vec![
        SceneItem { geometry: Some(0), matrix: Some(m1()), look: Some("#ff0000".into()), lines: false },
        SceneItem { geometry: Some(0), matrix: Some(m2()), look: Some("mat:brick-red".into()), lines: false },
        SceneItem { geometry: Some(1), matrix: None, look: Some("#00ff00".into()), lines: false },
        SceneItem { geometry: Some(1), matrix: Some(m1()), look: Some("mat:metal-steel".into()), lines: true },
        SceneItem { geometry: Some(1), matrix: None, look: None, lines: true },
        SceneItem { geometry: None, matrix: None, look: None, lines: false },
    ]
}
fn looks() -> HashMap<String, String> {
    HashMap::from([("#00ff00".to_string(), "glass".to_string())])
}
fn check(out: &PackSceneOut, exp: &Value, name: &str) {
    let o = &out.out;
    assert_eq!(h_u32(&o.header), exp["header"].as_u64().unwrap(), "{name} header");
    assert_eq!(h_f32(&o.tris), exp["tris"].as_u64().unwrap(), "{name} tris");
    assert_eq!(h_f32(&o.attrs), exp["attrs"].as_u64().unwrap(), "{name} attrs");
    assert_eq!(h_u32(&o.nodes), exp["nodes"].as_u64().unwrap(), "{name} nodes");
    assert_eq!(h_f32(&o.mats), exp["mats"].as_u64().unwrap(), "{name} mats");
    assert_eq!(h_f32(&o.ldat), exp["ldat"].as_u64().unwrap(), "{name} ldat");
    assert_eq!(hash(&o.textures), exp["textures"].as_u64().unwrap(), "{name} textures");
    let c = &exp["counts"];
    let cnt = &o.counts;
    assert_eq!(cnt.tris as u64, c["tris"].as_u64().unwrap(), "{name} c.tris");
    assert_eq!(u64::from(cnt.nodes), c["nodes"].as_u64().unwrap(), "{name} c.nodes");
    assert_eq!(u64::from(cnt.instances), c["instances"].as_u64().unwrap(), "{name} c.instances");
    assert_eq!(cnt.mats as u64, c["mats"].as_u64().unwrap(), "{name} c.mats");
    assert_eq!(cnt.lights as u64, c["lights"].as_u64().unwrap(), "{name} c.lights");
    assert_eq!(cnt.bounded as u64, c["bounded"].as_u64().unwrap(), "{name} c.bounded");
    assert_eq!(cnt.tri_lights as u64, c["triLights"].as_u64().unwrap(), "{name} c.triLights");
    assert_eq!(cnt.portals as u64, c["portals"].as_u64().unwrap(), "{name} c.portals");
    assert_eq!(cnt.textures as u64, c["textures"].as_u64().unwrap(), "{name} c.textures");
    let keys: Vec<String> = exp["keys"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    assert_eq!(o.keys, keys, "{name} keys");
    assert_eq!(o.max_bounces, exp["maxBounces"].as_i64().unwrap(), "{name} maxBounces");
    let b = &exp["bounds"];
    for k in 0..3 {
        assert!(near(o.c[k], b["c"][k].as_f64().unwrap()), "{name} c[{k}]");
    }
    assert!(near(o.r, b["R"].as_f64().unwrap()), "{name} R");
    assert_eq!(u64::from(o.flags), exp["flags"].as_u64().unwrap(), "{name} flags");
    assert_eq!(o.w, exp["w"].as_u64().unwrap() as usize, "{name} w");
    assert_eq!(o.h, exp["h"].as_u64().unwrap() as usize, "{name} h");
    assert_eq!(o.two_level, exp["twoLevel"].as_bool().unwrap(), "{name} twoLevel");
    assert_eq!(o.caustics, exp["caustics"].as_bool().unwrap(), "{name} caustics");
    assert!(near(o.caustic_paths, exp["causticPaths"].as_f64().unwrap()), "{name} causticPaths");
    let gs = exp["groups"].as_array().unwrap();
    assert_eq!(o.groups.len(), gs.len(), "{name} groups len");
    for (g, eg) in o.groups.iter().zip(gs.iter()) {
        assert_eq!(g.key, eg["key"].as_str().unwrap(), "{name} group key");
        assert_eq!(g.kind, eg["kind"].as_str().unwrap(), "{name} group kind");
        match (&g.name, &eg["name"]) {
            (Some(n), Value::String(e)) => assert_eq!(n, e, "{name} group name"),
            (None, Value::Null) => {}
            (a, b) => panic!("{name} group name: {:?} vs {:?}", a, b),
        }
    }
    assert_eq!(o.aux_stride, exp["auxStride"].as_u64().unwrap() as usize, "{name} auxStride");
    match (&o.obj_of_id, &exp["objOfId"]) {
        (None, Value::Null) => {}
        (Some(v), Value::Array(a)) => {
            let e: Vec<i64> = a.iter().map(|x| x.as_i64().unwrap()).collect();
            assert_eq!(v, &e, "{name} objOfId");
        }
        (a, b) => panic!("{name} objOfId: {:?} vs {:?}", a, b),
    }
    let notes: Vec<String> = exp["notes"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    assert_eq!(out.notes, notes, "{name} notes");
    let l = &exp["lens"];
    assert_eq!(o.tris.len() as u64, l["tris"].as_u64().unwrap(), "{name} tris len");
    assert_eq!(o.attrs.len() as u64, l["attrs"].as_u64().unwrap(), "{name} attrs len");
    assert_eq!(o.nodes.len() as u64, l["nodes"].as_u64().unwrap(), "{name} nodes len");
    assert_eq!(o.mats.len() as u64, l["mats"].as_u64().unwrap(), "{name} mats len");
    assert_eq!(o.ldat.len() as u64, l["ldat"].as_u64().unwrap(), "{name} ldat len");
    assert_eq!(o.textures.len() as u64, l["textures"].as_u64().unwrap(), "{name} textures len");
}

#[test]
fn pt_pack_packscene_oracle() {
    let all: Value = serde_json::from_str(ORACLE).unwrap();
    let geos = vec![g1(), g2()];
    let s_clear = json!({"sky": "clear", "ground": true});
    // two-level instancing
    {
        let items = base_items();
        let lk = looks();
        let scene = SceneIn {
            up: Some([0.0, 0.0, 1.0]),
            bounds: Some(SceneBounds { min: [-1.0, -1.0, 0.0], max: [2.0, 1.0, 2.0] }),
            geometries: &geos,
            items: &items,
            clip: &[],
            ground_at: Some(0.25),
            sun: Some([0.3, 0.4, 0.8]),
            lights: &[lamp_p()],
            default_color: "#e6e3dc",
            looks: Some(&lk),
            camera: cam(),
        };
        let opts = SceneOpts { w: 4, h: 3, images: None, instancing: true, hdri: None, camera1: None, volume_data: None };
        let out = pack_scene(&scene, Some(&s_clear), &opts).unwrap();
        check(&out, &all["two_level"], "two_level");
        // one-level (instancing off)
        let opts = SceneOpts { instancing: false, ..opts };
        let out = pack_scene(&scene, Some(&s_clear), &opts).unwrap();
        check(&out, &all["one_level"], "one_level");
        // section clip forces one level
        let clip = [Plane { n: [0.0, 0.0, 1.0], d: 0.5 }];
        let scene = SceneIn { clip: &clip, ..scene };
        let opts = SceneOpts { w: 4, h: 3, images: None, instancing: true, hdri: None, camera1: None, volume_data: None };
        let out = pack_scene(&scene, Some(&s_clear), &opts).unwrap();
        check(&out, &all["clip"], "clip");
    }
    // image layer
    {
        let items = vec![
            SceneItem { geometry: Some(0), matrix: Some(m1()), look: Some("img:photo#a1b2c3".into()), lines: false },
            SceneItem { geometry: Some(1), matrix: None, look: Some("#ffffff".into()), lines: false },
        ];
        let lk = looks();
        let images = HashMap::from([("img:photo#a1b2c3".to_string(), vec![1u8, 2, 3, 4, 5, 6, 7, 8])]);
        let scene = SceneIn {
            up: Some([0.0, 0.0, 1.0]),
            bounds: Some(SceneBounds { min: [-1.0, -1.0, 0.0], max: [2.0, 1.0, 2.0] }),
            geometries: &geos,
            items: &items,
            clip: &[],
            ground_at: Some(0.25),
            sun: Some([0.3, 0.4, 0.8]),
            lights: &[lamp_p()],
            default_color: "#e6e3dc",
            looks: Some(&lk),
            camera: cam(),
        };
        let opts = SceneOpts { w: 4, h: 3, images: Some(&images), instancing: false, hdri: None, camera1: None, volume_data: None };
        let out = pack_scene(&scene, Some(&s_clear), &opts).unwrap();
        check(&out, &all["img_layer"], "img_layer");
    }
    // a node material with baked layers and emissive triangles (two-level glow mesh)
    {
        let node = MaterialEntry {
            id: "nodeEmis".into(),
            cat: "mine".into(),
            name: String::new(),
            color: "#112233".into(),
            rough: 0.5,
            metal: 0.0,
            glass: 0.0,
            tex: None,
            bump: 0.0,
            ior: None,
            disp: None,
            node: true,
            pbr: Some(
                json!({"base_color": [0.2, 0.3, 0.4], "emission_color": [1, 0.5, 0.2], "emission_luminance": 3, "geometry_thin_walled": false}),
            ),
            mapping: None,
            size: None,
            rev: None,
            layers: Some(Arc::new(|_size| {
                Some(MaterialLayers {
                    base: Some(vec![9u8; 16]),
                    data: None,
                    emit: Some(vec![7u8; 16]),
                    size: [2.0, 4.0],
                    rough: true,
                    normal: false,
                    metal: true,
                    opacity: false,
                    mapping: 2,
                    sharpness: 6.0,
                    normal_strength: 0.75,
                })
            })),
        };
        set_document_materials(&[node]);
        let items = vec![
            SceneItem { geometry: Some(0), matrix: Some(m1()), look: Some("mat:nodeEmis".into()), lines: false },
            SceneItem { geometry: Some(0), matrix: Some(m2()), look: Some("mat:nodeEmis".into()), lines: false },
            SceneItem { geometry: Some(1), matrix: None, look: Some("#ffffff".into()), lines: false },
        ];
        let lk = looks();
        let scene = SceneIn {
            up: Some([0.0, 0.0, 1.0]),
            bounds: Some(SceneBounds { min: [-1.0, -1.0, 0.0], max: [2.0, 1.0, 2.0] }),
            geometries: &geos,
            items: &items,
            clip: &[],
            ground_at: Some(0.25),
            sun: Some([0.3, 0.4, 0.8]),
            lights: &[lamp_p()],
            default_color: "#e6e3dc",
            looks: Some(&lk),
            camera: cam(),
        };
        let opts = SceneOpts { w: 4, h: 3, images: None, instancing: true, hdri: None, camera1: None, volume_data: None };
        let out = pack_scene(&scene, Some(&s_clear), &opts).unwrap();
        check(&out, &all["emissive_layers"], "emissive_layers");
        set_document_materials(&[]);
    }
    // no ground, no bounds, single item
    {
        let items = vec![SceneItem { geometry: Some(1), matrix: None, look: Some("#ffffff".into()), lines: false }];
        let scene = SceneIn {
            up: Some([0.0, 0.0, 1.0]),
            bounds: None,
            geometries: &geos,
            items: &items,
            clip: &[],
            ground_at: None,
            sun: None,
            lights: &[],
            default_color: "#e6e3dc",
            looks: None,
            camera: cam(),
        };
        let s = json!({"sky": "clear", "ground": false});
        let opts = SceneOpts { w: 2, h: 2, images: None, instancing: true, hdri: None, camera1: None, volume_data: None };
        let out = pack_scene(&scene, Some(&s), &opts).unwrap();
        check(&out, &all["noground"], "noground");
    }
    // two-point camera + camera1, overcast night
    {
        let items = base_items();
        let lk = looks();
        let scene = SceneIn {
            up: Some([0.0, 0.0, 1.0]),
            bounds: None,
            geometries: &geos,
            items: &items,
            clip: &[],
            ground_at: None,
            sun: None,
            lights: &[],
            default_color: "#e6e3dc",
            looks: Some(&lk),
            camera: cam(),
        };
        let s = json!({"sky": "overcast", "ground": true, "twoPoint": true, "projection": "normal"});
        let c1 = cam1();
        let opts = SceneOpts { w: 4, h: 3, images: None, instancing: true, hdri: None, camera1: Some(c1), volume_data: None };
        let out = pack_scene(&scene, Some(&s), &opts).unwrap();
        check(&out, &all["twopoint"], "twopoint");
    }
    // elements + lightMix + denoise (guides) + caustics
    {
        let items = vec![
            SceneItem { geometry: Some(0), matrix: Some(m1()), look: Some("#ff0000".into()), lines: false },
            SceneItem { geometry: Some(1), matrix: None, look: Some("img:pic".into()), lines: false },
        ];
        let lk = looks();
        let scene = SceneIn {
            up: Some([0.0, 0.0, 1.0]),
            bounds: Some(SceneBounds { min: [-1.0, -1.0, 0.0], max: [2.0, 1.0, 2.0] }),
            geometries: &geos,
            items: &items,
            clip: &[],
            ground_at: Some(0.25),
            sun: Some([0.3, 0.4, 0.8]),
            lights: &[lamp_p()],
            default_color: "#e6e3dc",
            looks: Some(&lk),
            camera: cam(),
        };
        let s = json!({"sky": "clear", "ground": true, "elements": true, "lightMix": true, "denoise": true, "caustics": true, "fov": 60});
        let opts = SceneOpts { w: 4, h: 3, images: None, instancing: true, hdri: None, camera1: None, volume_data: None };
        let out = pack_scene(&scene, Some(&s), &opts).unwrap();
        check(&out, &all["denoise_elems"], "denoise_elems");
    }
}
