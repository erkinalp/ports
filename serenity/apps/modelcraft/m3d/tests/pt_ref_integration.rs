//! Oracle from node with app/render/pt-pack.js (packScene), app/render/pt-ref.js and app/render/pt-sampler.js at
//! modelcraft-v0.14.0: a packed scene built by packScene with caustics on (dispersive gem cube, diffuse cube, thin
//! glass cube sharing one geometry, ground, sun and a lamp: the packed buffers, the caustic block read, radiance,
//! render accum, lightTrace via the block and toBytes) and a second scene with fog + a cloud grid volume (media).
use cc_m3d::pt_pack::{CamPair, GeometryData, Lamp, PackSceneOut, SceneBounds, SceneIn, SceneItem, SceneOpts, pack_scene};
use cc_m3d::pt_ref::{PackedRef, RenderOpts, Tracer, to_bytes};
use cc_m3d::pt_sampler::blue_noise;
use serde_json::{Value, json};
use std::collections::HashMap;

const ORACLE: &str = r###"{"caustic": {"packed": {"header": 3608947943, "tris": 292883393, "attrs": 2592565781, "nodes": 3712590365, "mats": 2404627211, "ldat": 401185265, "textures": 1415355845}, "counts": {"tris": 14, "nodes": 4, "instances": 4, "lights": 3}, "caustics": true, "R": 3.092329263687134, "radiance": [[0, 0, 0, [0, 0, 1.4790414876387394]], [1, 0, 0, [0, 1.9637077310793822, 0]], [2, 1, 0, [0, 0, 1.874952895112934]], [3, 2, 1, [0, 0, 1.4437463071781875]], [1, 1, 2, [0, 0, 1.3617759009603976]], [2, 1, 1, [0, 0.4069508576999391, 0]]], "accum": [0, 0.07395679866385019, 1.4790414876387394, 2, 0.5531032884517033, 1.9637077310793822, 0, 2, 0.41605188655620495, 0, 2.628205163918784, 2, 0.16189108334831104, 0.44638267952948496, 0, 2, 0.1620893103610052, 0, 1.5665268942037576, 2, 0.03690574483606526, 0.18332652982615258, 0, 2, 0, 0.4069508576999391, 1.874952895112934, 2, 0, 0.22942076699941352, 0.20723045437006132, 2, 0.2907311800296918, 3.420773180660703, 0, 2, 0.5629572337475885, 0.999816569569925, 0, 2, 0.39810588699620114, 0, 1.0603975578593665, 2, 0, 0.06154486350125468, 1.4437463071781875, 2], "light": [0, 0, 0, 0, 1.7153051417309928, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], "lightDirect": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0.8587857240923921, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0.8514930268813944, 0, 0, 0], "bytes": [29, 56, 232, 255, 184, 239, 125, 255, 197, 5, 247, 255, 18, 173, 4, 255, 110, 0, 234, 255, 0, 108, 0, 255, 79, 169, 236, 255, 0, 127, 109, 255, 217, 247, 172, 255, 178, 216, 72, 255, 195, 0, 220, 255, 23, 48, 231, 255]}, "media": {"packed": {"header": 829472905, "tris": 292883393, "attrs": 2592565781, "nodes": 3136250072, "mats": 2775619045, "ldat": 3562624724, "textures": 1415355845}, "counts": {"tris": 14, "nodes": 4, "instances": 3, "lights": 3}, "caustics": false, "R": 3.092329263687134, "radiance": [[0, 0, 0, [0.201260225290376, 0.14193042481636975, 0.09700099333976982]], [1, 0, 0, [0.5506933867513291, 0.3486433005194558, 0.2249402616010158]], [2, 1, 0, [0.22821309657574806, 0.1476323271892318, 0.10187124795352194]], [3, 2, 1, [0.18873996634327134, 0.20373410234144884, 0.29046287248083236]], [1, 1, 2, [0.2674131962474399, 0.15511690031153258, 0.06766910687381157]], [2, 1, 1, [0.367052468743925, 0.24510756502034048, 0.17718732364172807]]], "accum": [0.4922641092021005, 0.4808117996180857, 0.6832749764903501, 2, 0.6931177726441192, 0.48203550861899847, 0.3359353536301907, 2, 3.1969663867445814, 3.129847016784347, 3.1266241357862135, 2, 0.2707842094387993, 0.25609697423577865, 0.3258747941458186, 2, 2.4419277740893435, 2.3516297464421876, 2.174232570823435, 2, 1.099958823988246, 0.8472934816438039, 0.614211837178432, 2, 0.595265565319673, 0.3927398922095723, 0.27905857159525, 2, 0.9471568724754542, 0.8359984065376277, 0.628911476014137, 2, 1.7822696144655428, 1.759544125492893, 1.8406919198115441, 2, 1.1020888045440502, 1.1788321107756692, 1.577448914994742, 2, 4.525172230109421, 3.841172551616301, 2.828202222685335, 2, 2.263167913807211, 2.0931631188938176, 1.7588009282522665, 2], "light": null, "lightDirect": null, "bytes": [179, 173, 193, 255, 212, 171, 144, 255, 245, 243, 243, 255, 139, 127, 142, 255, 241, 239, 236, 255, 228, 205, 185, 255, 206, 156, 130, 255, 219, 205, 187, 255, 235, 232, 232, 255, 219, 220, 228, 255, 250, 246, 241, 255, 241, 236, 231, 255]}, "pkA": {"ldat": 205, "tris": 168, "caustics": true, "causticPaths": 4096, "counts": {"tris": 14, "nodes": 4, "instances": 4, "mats": 4, "lights": 3, "bounded": 1, "triLights": 0, "portals": 6, "textures": 0}}, "pkB": {"ldat": 13948, "tris": 168, "caustics": false, "causticPaths": 0, "counts": {"tris": 14, "nodes": 4, "instances": 3, "mats": 3, "lights": 3, "bounded": 1, "triLights": 0, "portals": 0, "textures": 0}}}"###;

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
fn cube_geom() -> GeometryData {
    let faces: [([f64; 3], [[f64; 3]; 4]); 6] = [
        ([0.0, 0.0, 1.0], [[-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]]),
        ([0.0, 0.0, -1.0], [[1.0, -1.0, -1.0], [-1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [1.0, 1.0, -1.0]]),
        ([1.0, 0.0, 0.0], [[1.0, -1.0, -1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, -1.0]]),
        ([-1.0, 0.0, 0.0], [[-1.0, -1.0, 1.0], [-1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, 1.0, 1.0]]),
        ([0.0, 1.0, 0.0], [[-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0]]),
        ([0.0, -1.0, 0.0], [[-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, -1.0, 1.0], [-1.0, -1.0, 1.0]]),
    ];
    let (mut pos, mut nor, mut uv) = (Vec::new(), Vec::new(), Vec::new());
    let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    for (n, v) in &faces {
        for idx in [0usize, 1, 2, 0, 2, 3] {
            let c = v[idx];
            pos.extend_from_slice(&[c[0] * 0.5, c[1] * 0.5, c[2] * 0.5]);
            nor.extend_from_slice(n);
            uv.extend_from_slice(&uvs[idx]);
        }
    }
    GeometryData { pos, nor, uv, index: Vec::new(), draw_start: 0, draw_count: None }
}
fn mat(s: f64, tx: f64, ty: f64, tz: f64) -> [f64; 16] {
    [s, 0.0, 0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, 0.0, s, 0.0, tx, ty, tz, 1.0]
}
fn cam() -> CamPair {
    CamPair {
        world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0, 1.0],
        proj: [1.2, 0.0, 0.0, 0.0, 0.0, 1.2, 0.0, 0.0, 0.0, 0.0, -1.002002002002002, -1.0, 0.0, 0.0, -0.20020020020020018, 0.0],
    }
}
fn lamp_p() -> Lamp {
    Lamp {
        kind: "point".into(),
        p: [1.0, -1.0, 1.8],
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
fn packed(out: PackSceneOut) -> PackedRef {
    let o = out.out;
    PackedRef { header: o.header, tris: o.tris, attrs: o.attrs, mats: o.mats, textures: o.textures, nodes: o.nodes, ldat: o.ldat }
}
fn compare(name: &str, pk: &PackedRef, exp: &Value) {
    let p = &exp["packed"];
    assert_eq!(h_u32(&pk.header), p["header"].as_u64().unwrap(), "{name} header");
    assert_eq!(h_f32(&pk.tris), p["tris"].as_u64().unwrap(), "{name} tris");
    assert_eq!(h_f32(&pk.attrs), p["attrs"].as_u64().unwrap(), "{name} attrs");
    assert_eq!(h_u32(&pk.nodes), p["nodes"].as_u64().unwrap(), "{name} nodes");
    assert_eq!(h_f32(&pk.mats), p["mats"].as_u64().unwrap(), "{name} mats");
    assert_eq!(h_f32(&pk.ldat), p["ldat"].as_u64().unwrap(), "{name} ldat");
    assert_eq!(hash(&pk.textures), p["textures"].as_u64().unwrap(), "{name} textures");
    let (w, h) = (4usize, 3usize);
    let mut t = Tracer::new(pk, blue_noise(), true, false);
    let cnt = t.counts();
    assert_eq!(cnt.0 as u64, exp["counts"]["tris"].as_u64().unwrap(), "{name} tris");
    assert_eq!(u64::from(cnt.1), exp["counts"]["nodes"].as_u64().unwrap(), "{name} nodes");
    assert_eq!(u64::from(cnt.2), exp["counts"]["instances"].as_u64().unwrap(), "{name} instances");
    assert_eq!(cnt.3 as u64, exp["counts"]["lights"].as_u64().unwrap(), "{name} lights");
    assert_eq!(t.caustics_on(), exp["caustics"].as_bool().unwrap(), "{name} caustics");
    assert!(near(t.r_radius, exp["R"].as_f64().unwrap()), "{name} R");
    let list = [[0i64, 0i64, 0i64], [1, 0, 0], [2, 1, 0], [3, 2, 1], [1, 1, 2], [2, 1, 1]];
    for (i, [px, py, s]) in list.into_iter().enumerate() {
        let ea = exp["radiance"][i].as_array().unwrap();
        let c = t.radiance(px, py, s);
        for k in 0..3 {
            assert!(near(c[k], ea[3][k].as_f64().unwrap()), "{name} radiance[{i}][{k}]: {} vs {}", c[k], ea[3][k]);
        }
    }
    let mut accum = vec![0.0f64; w * h * 4];
    t.render(&mut accum, &mut [], RenderOpts { spp: 2, s0: 0, x0: 0, y0: 0, x1: w, y1: h });
    let ea = exp["accum"].as_array().unwrap();
    assert_eq!(accum.len(), ea.len(), "{name} accum len");
    for (i, (a, b)) in accum.iter().zip(ea.iter()).enumerate() {
        assert!(near(*a, b.as_f64().unwrap()), "{name} accum[{i}] {a} vs {b}");
    }
    let bytes = to_bytes(&accum, w, h, 0.5, Some([1.05, 1.0, 0.95]));
    let eb: Vec<u8> = exp["bytes"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u8).collect();
    assert_eq!(bytes, eb, "{name} bytes");
    if exp["light"].is_null() {
        assert!(!t.caustics_on(), "{name}: lightTrace expected null only without caustics");
    } else {
        let mut light = vec![0.0f64; w * h * 4];
        t.light_trace(0, &mut light, 64, true);
        let el = exp["light"].as_array().unwrap();
        for (i, (a, b)) in light.iter().zip(el.iter()).enumerate() {
            assert!(near(*a, b.as_f64().unwrap()), "{name} light[{i}] {a} vs {b}");
        }
        let mut direct = vec![0.0f64; w * h * 4];
        t.light_trace(1, &mut direct, 128, true);
        let ed = exp["lightDirect"].as_array().unwrap();
        for (i, (a, b)) in direct.iter().zip(ed.iter()).enumerate() {
            assert!(near(*a, b.as_f64().unwrap()), "{name} lightDirect[{i}] {a} vs {b}");
        }
    }
}

#[test]
fn pt_ref_integration_oracle() {
    let all: Value = serde_json::from_str(ORACLE).unwrap();
    let geos = vec![cube_geom()];
    let lk: HashMap<String, String> = HashMap::from([("#00ff00".to_string(), "glass".to_string())]);
    // caustics: a solid dispersive gem cube, a diffuse cube, a thin glass cube sharing one geometry, ground, sun and a lamp
    {
        let items = vec![
            SceneItem { geometry: Some(0), matrix: Some(mat(0.8, 0.0, 0.0, 1.2)), look: Some("mat:gem-diamond".into()), lines: false },
            SceneItem { geometry: Some(0), matrix: Some(mat(0.7, 1.6, 0.0, 0.5)), look: Some("#cc8855".into()), lines: false },
            SceneItem { geometry: Some(0), matrix: Some(mat(0.5, -1.6, 0.0, 0.5)), look: Some("mat:glass-clear".into()), lines: false },
        ];
        let scene = SceneIn {
            up: Some([0.0, 0.0, 1.0]),
            bounds: Some(SceneBounds { min: [-2.0, -2.0, 0.0], max: [2.0, 2.0, 2.5] }),
            geometries: &geos,
            items: &items,
            clip: &[],
            ground_at: Some(0.0),
            sun: Some([0.3, 0.4, 0.8]),
            lights: &[lamp_p()],
            default_color: "#e6e3dc",
            looks: Some(&lk),
            camera: cam(),
        };
        let s = json!({"sky": "clear", "ground": true, "caustics": true, "projection": "normal"});
        let opts = SceneOpts { w: 4, h: 3, images: None, instancing: true, hdri: None, camera1: None, volume_data: None };
        let out = pack_scene(&scene, Some(&s), &opts).unwrap();
        assert!(out.out.caustics && near(out.out.caustic_paths, 4096.0), "pkA caustic block");
        assert_eq!(out.out.counts.portals as u64, all["pkA"]["counts"]["portals"].as_u64().unwrap(), "pkA portals");
        assert_eq!(out.out.ldat.len() as u64, all["pkA"]["ldat"].as_u64().unwrap(), "pkA ldat len");
        let pk = packed(out);
        compare("caustic", &pk, &all["caustic"]);
    }
    // media: fog and a cloud grid volume
    {
        let items = vec![
            SceneItem { geometry: Some(0), matrix: Some(mat(0.8, 0.0, 0.0, 0.8)), look: Some("#cc8855".into()), lines: false },
            SceneItem { geometry: Some(0), matrix: Some(mat(0.5, 1.2, 0.0, 0.6)), look: Some("mat:glass-clear".into()), lines: false },
        ];
        let scene = SceneIn {
            up: Some([0.0, 0.0, 1.0]),
            bounds: Some(SceneBounds { min: [-2.0, -2.0, 0.0], max: [2.0, 2.0, 2.5] }),
            geometries: &geos,
            items: &items,
            clip: &[],
            ground_at: Some(0.0),
            sun: Some([0.3, 0.4, 0.8]),
            lights: &[lamp_p()],
            default_color: "#e6e3dc",
            looks: Some(&lk),
            camera: cam(),
        };
        let s = json!({"sky": "clear", "ground": true, "caustics": false, "fog": {"on": true, "visibility": 6, "top": 3, "g": 0.5, "color": "#ffffff"}, "volume": {"on": true, "kind": "cloud", "dx": 0, "dy": 0, "dz": 1, "size": 3, "yaw": 0, "density": 0.4, "g": 0.3, "color": "#ffffff", "res": 24, "seed": 1}});
        let opts = SceneOpts { w: 4, h: 3, images: None, instancing: true, hdri: None, camera1: None, volume_data: None };
        let out = pack_scene(&scene, Some(&s), &opts).unwrap();
        assert_eq!(out.out.ldat.len() as u64, all["pkB"]["ldat"].as_u64().unwrap(), "pkB ldat len");
        let pk = packed(out);
        compare("media", &pk, &all["media"]);
    }
}
