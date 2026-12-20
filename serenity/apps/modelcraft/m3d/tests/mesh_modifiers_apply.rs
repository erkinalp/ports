//! Oracle from node with app/mesh/modifiers.js, app/mesh/mod-eval.js, app/mesh.js and app/mesh/primitives.js at
//! modelcraft-v0.14.0: subdividedFaces, applyMod for all 17 modifiers, evaluate (flags, upTo, budget, render, refs),
//! makeLattice and cleanLattice.
use std::collections::HashMap;

use cc_m3d::error::{Error, Res};
use cc_m3d::gridbin::BoolOps;
use cc_m3d::mesh_modifiers::{
    ApplyOut, INLINE_FACES, ModSpec, RefData, VIEW_FACES, apply_mod, clean_lattice, clean_mods, evaluate, make_lattice, subdivided_faces,
    triangles_of,
};
use cc_m3d::mesh_primitives::{PrimOpts, make_primitive};
use cc_m3d::mesh_relief::Picture;
use cc_m3d::mesh_ws::{FL_SHARP, Mesh};
use serde_json::{Value, json};

fn cube() -> Mesh {
    make_primitive("cube", &PrimOpts { size: Some(1.0), ..Default::default() }).unwrap()
}
fn plane() -> Mesh {
    make_primitive("plane", &PrimOpts { size: Some(1.0), ..Default::default() }).unwrap()
}
fn quad() -> Mesh {
    Mesh::from_lists(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]], &[vec![0, 1, 2, 3]]).unwrap()
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-5 * (1.0 + b.abs())
}
fn mod_of(ty: &str, params: Value) -> ModSpec {
    clean_mods(&json!([{"type": ty, "params": params}]))[0].clone()
}
fn run(mesh: &Mesh, ty: &str, params: Value) -> ApplyOut {
    let m = mod_of(ty, params);
    apply_mod(mesh, &m, false, None, None, 0.0).unwrap()
}
fn run_ref(mesh: &Mesh, ty: &str, params: Value, r: Option<&RefData>, render: bool, budget: f64) -> ApplyOut {
    let m = mod_of(ty, params);
    apply_mod(mesh, &m, render, r, None, budget).unwrap()
}
/// (verts, faces, edges, tris) of a mesh.
fn sh(m: &Mesh) -> (usize, usize, usize, usize) {
    let i = m.info();
    (i.verts, i.faces, i.edges, i.tris)
}
fn av(m: &Mesh) -> (f64, Option<f64>) {
    let i = m.info();
    (i.area, i.volume)
}
fn pos_near(m: &Mesh, v: i32, want: [f64; 3], what: &str) {
    let q = m.pos(v);
    assert!(near(q[0], want[0]) && near(q[1], want[1]) && near(q[2], want[2]), "{what}: got {q:?}, want {want:?}");
}

#[test]
fn modifiers_apply_oracle() {
    // subdividedFaces
    assert_eq!([0, 1, 2, 3].map(|l| subdivided_faces(&cube(), l)), [6.0, 24.0, 96.0, 384.0], "JS subdividedFaces cube");
    assert_eq!([0, 1, 2].map(|l| subdivided_faces(&quad(), l)), [1.0, 4.0, 16.0], "JS subdividedFaces quad");

    // scale
    let r = run(&cube(), "scale", json!({"factors": [2, 3, 0.5]}));
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS scale shape");
    assert!(near(av(&r.mesh).0, 17.0) && near(av(&r.mesh).1.unwrap_or(0.0), 3.0), "JS scale area/volume");
    pos_near(&r.mesh, 0, [-1.0, -1.5, 0.0], "JS scale v0");
    pos_near(&r.mesh, 6, [1.0, 1.5, 0.5], "JS scale v6");
    assert!(r.notes.is_empty());

    // mirror (default x=true in the cleaner)
    let q = quad();
    let r = run(&q, "mirror", json!({"x": true, "merge": true, "dist": 0.001}));
    assert_eq!(sh(&r.mesh), (6, 2, 7, 4), "JS mirrorXMerge shape");
    assert!(near(av(&r.mesh).0, 2.0) && av(&r.mesh).1.is_none(), "JS mirrorXMerge area");
    let r = run(&q, "mirror", json!({"x": true, "merge": false}));
    assert_eq!(sh(&r.mesh), (8, 2, 8, 4), "JS mirrorXNoMerge shape");
    let r = run(&q, "mirror", json!({"x": true, "y": true, "merge": true}));
    assert_eq!(sh(&r.mesh), (9, 4, 12, 8), "JS mirrorXYMerge shape");
    assert!(near(av(&r.mesh).0, 4.0), "JS mirrorXYMerge area");
    let r = run(&q, "mirror", json!({"z": true, "merge": true}));
    assert_eq!(sh(&r.mesh), (6, 4, 8, 8), "JS mirrorZPlane shape");
    assert!(near(av(&r.mesh).0, 4.0) && r.mesh.info().closed, "JS mirrorZPlane area/closed");

    // array
    let r = run(&q, "array", json!({"count": 3, "mode": "linear", "rel": [1, 0, 0]}));
    assert_eq!(sh(&r.mesh), (12, 3, 12, 6), "JS arrayLin shape");
    assert!(near(av(&r.mesh).0, 3.0), "JS arrayLin area");
    pos_near(&r.mesh, 3, [0.0, 1.0, 0.0], "JS arrayLin v3");
    let r = run(&q, "array", json!({"count": 3, "mode": "linear", "rel": [1, 0, 0], "merge": true, "dist": 0.001}));
    assert_eq!(sh(&r.mesh), (8, 3, 10, 6), "JS arrayLinMerge shape");
    let r = run(&q, "array", json!({"count": 4, "mode": "radial", "axis": "z", "angle": 360, "rel": [1, 1, 1]}));
    assert_eq!(sh(&r.mesh), (16, 4, 16, 8), "JS arrayRadial shape");
    assert!(near(av(&r.mesh).0, 4.0), "JS arrayRadial area");
    let r = run(&q, "array", json!({"count": 3, "mode": "radial", "axis": "z", "angle": 180, "rel": [1, 1, 1]}));
    assert_eq!(sh(&r.mesh), (12, 3, 12, 6), "JS arrayRadial180 shape");
    let pts = RefData::Curve { pts: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]] };
    let r = run_ref(&q, "array", json!({"count": 5, "mode": "curve", "rel": [1, 0, 0], "curve": "d1"}), Some(&pts), false, 0.0);
    assert_eq!(sh(&r.mesh), (16, 4, 16, 8), "JS arrayCurve shape");
    let b = r.mesh.bounds().unwrap();
    assert!(
        near(b.min[0], 0.0)
            && near(b.min[1], 0.0)
            && near(b.min[2], 0.0)
            && near(b.max[0], 2.0)
            && near(b.max[1], 1.0)
            && near(b.max[2], 1.5),
        "JS arrayCurve bbox {:?} {:?}",
        b.min,
        b.max
    );
    pos_near(&r.mesh, 1, [1.0, 0.0, 0.0], "JS arrayCurve v1");
    let r = run(&q, "array", json!({"count": 3, "mode": "curve", "rel": [1, 0, 0], "curve": "d1"}));
    assert_eq!(sh(&r.mesh), (12, 3, 12, 6), "JS arrayCurveNoRef shape (falls back to linear)");
    assert!(r.notes.is_empty());

    // subsurf
    let c = cube();
    let r = run_ref(&c, "subsurf", json!({"levels": 1, "adaptive": false, "limit": false}), None, false, 0.0);
    assert_eq!(sh(&r.mesh), (26, 24, 48, 48), "JS sub1 shape");
    assert!(near(av(&r.mesh).0, 2.881936) && near(av(&r.mesh).1.unwrap_or(0.0), 0.416667), "JS sub1 area/volume");
    pos_near(&r.mesh, 0, [-0.277778, -0.277778, 0.222222], "JS sub1 v0");
    assert_eq!(r.info, json!({}), "JS sub1 info empty");
    let r = run_ref(&c, "subsurf", json!({"levels": 2, "adaptive": false, "limit": false}), None, false, 0.0);
    assert_eq!(sh(&r.mesh), (98, 96, 192, 192), "JS sub2 shape");
    assert!(near(av(&r.mesh).0, 2.431929) && near(av(&r.mesh).1.unwrap_or(0.0), 0.350117), "JS sub2 area/volume");
    pos_near(&r.mesh, 0, [-0.25463, -0.25463, 0.24537], "JS sub2 v0");
    let r = run_ref(&c, "subsurf", json!({"levels": 1, "adaptive": false, "limit": false, "flat": true}), None, false, 0.0);
    assert_eq!(sh(&r.mesh), (26, 24, 48, 48), "JS sub1Flat shape");
    assert!(near(av(&r.mesh).0, 6.0) && near(av(&r.mesh).1.unwrap_or(0.0), 1.0), "JS sub1Flat area/volume");
    // adaptive budget lowers the view level and records it
    let r = run_ref(&c, "subsurf", json!({"levels": 3, "adaptive": true}), None, false, 300.0);
    assert_eq!(sh(&r.mesh), (98, 96, 192, 192), "JS sub3Budget shape");
    assert_eq!(r.info["level"].as_i64(), Some(2), "JS sub3Budget info.level 2");
    assert!(near(av(&r.mesh).0, 2.431929), "JS sub3Budget area");
    let r = run_ref(&c, "subsurf", json!({"levels": 3, "adaptive": true}), None, false, 0.0);
    assert_eq!(sh(&r.mesh), (386, 384, 768, 768), "JS sub3NoBudget shape");
    assert!(near(av(&r.mesh).0, 2.331723) && near(av(&r.mesh).1.unwrap_or(0.0), 0.333078), "JS sub3NoBudget area/volume");
    // render: renderLevels and the limit surface
    let r = run_ref(&c, "subsurf", json!({"levels": 1, "renderLevels": 2, "limit": true}), None, true, 0.0);
    assert_eq!(sh(&r.mesh), (98, 96, 192, 192), "JS subRenderLimit shape");
    assert!(near(av(&r.mesh).0, 2.225103) && near(av(&r.mesh).1.unwrap_or(0.0), 0.306573), "JS subRenderLimit area/volume");
    pos_near(&r.mesh, 0, [-0.25, -0.25, 0.25], "JS subRenderLimit v0");
    let r = run_ref(&c, "subsurf", json!({"levels": 1, "renderLevels": 1, "limit": false}), None, true, 0.0);
    assert_eq!(sh(&r.mesh), (26, 24, 48, 48), "JS subRenderNoLimit shape");
    assert!(near(av(&r.mesh).0, 2.881936), "JS subRenderNoLimit area");
    let r = run_ref(&c, "subsurf", json!({"levels": 1, "renderLevels": 1, "limit": true, "flat": true}), None, true, 0.0);
    assert_eq!(sh(&r.mesh), (26, 24, 48, 48), "JS subRenderFlat shape");
    assert!(near(av(&r.mesh).0, 6.0) && near(av(&r.mesh).1.unwrap_or(0.0), 1.0), "JS subRenderFlat area/volume");

    // bevel
    let r = run(&c, "bevel", json!({"width": 0.05, "segments": 2, "profile": 0.5, "angle": 30}));
    assert_eq!(sh(&r.mesh), (48, 38, 84, 92), "JS bevel2 shape");
    assert!(near(av(&r.mesh).0, 5.748357) && near(av(&r.mesh).1.unwrap_or(0.0), 0.992802), "JS bevel2 area/volume");
    assert!(r.notes.is_empty());
    let r = run(&c, "bevel", json!({"width": 0.05, "segments": 1, "profile": 0.5, "angle": 30}));
    assert_eq!(sh(&r.mesh), (24, 26, 48, 44), "JS bevel1 shape");
    assert!(near(av(&r.mesh).0, 5.640996) && near(av(&r.mesh).1.unwrap_or(0.0), 0.985667), "JS bevel1 area/volume");
    let r = run(&c, "bevel", json!({"width": 0, "segments": 2, "angle": 30}));
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS bevel0 shape");
    assert!(near(av(&r.mesh).0, 6.0), "JS bevel0 area");

    // solidify
    let r = run(&q, "solidify", json!({"thickness": 0.1, "offset": -1, "rim": true}));
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS solidQuadRim shape");
    assert!(near(av(&r.mesh).0, 2.4) && near(av(&r.mesh).1.unwrap_or(0.0), 0.1), "JS solidQuadRim area/volume");
    pos_near(&r.mesh, 4, [0.0, 0.0, -0.1], "JS solidQuadRim v4");
    let r = run(&q, "solidify", json!({"thickness": 0.1, "offset": 0, "rim": true}));
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS solidQuadMid shape");
    pos_near(&r.mesh, 0, [0.0, 0.0, 0.05], "JS solidQuadMid v0");
    let r = run(&q, "solidify", json!({"thickness": 0.1, "offset": -1, "rim": false}));
    assert_eq!(sh(&r.mesh), (8, 2, 8, 4), "JS solidQuadNoRim shape");
    assert!(near(av(&r.mesh).0, 2.0), "JS solidQuadNoRim area");
    let r = run(&c, "solidify", json!({"thickness": 0.1, "offset": -1, "rim": true}));
    assert_eq!(sh(&r.mesh), (16, 12, 24, 24), "JS solidCube shape");
    assert!(near(av(&r.mesh).0, 10.694359) && near(av(&r.mesh).1.unwrap_or(0.0), 0.30795), "JS solidCube area/volume");

    // displace
    let r = run(&c, "displace", json!({"strength": 0.2, "scale": 0.5, "seed": 3, "dir": "z"}));
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS dispZ shape");
    assert!(near(av(&r.mesh).0, 6.428383) && near(av(&r.mesh).1.unwrap_or(0.0), 1.141165), "JS dispZ area/volume");
    pos_near(&r.mesh, 0, [-0.5, -0.5, -0.053149], "JS dispZ v0");
    pos_near(&r.mesh, 2, [0.5, 0.5, -0.104596], "JS dispZ v2");
    let r = run(&c, "displace", json!({"strength": 0.2, "scale": 0.5, "seed": 3, "dir": "normal"}));
    assert!(near(av(&r.mesh).0, 6.327775) && near(av(&r.mesh).1.unwrap_or(0.0), 1.073841), "JS dispN area/volume");
    pos_near(&r.mesh, 0, [-0.469314, -0.469314, 0.030686], "JS dispN v0");
    let r = run(&c, "displace", json!({"strength": 0, "scale": 1, "seed": 1, "dir": "normal"}));
    assert!(near(av(&r.mesh).0, 6.0) && near(av(&r.mesh).1.unwrap_or(0.0), 1.0), "JS dispTiny area/volume");

    // relief
    let r = run(&c, "relief", json!({"pattern": "knurl", "size": 1, "depth": 0.1, "sharp": 0, "seed": 1, "lay": "box"}));
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS reliefBox shape");
    assert_eq!(r.info["ball"], Value::Null, "JS reliefBox info.ball null");
    assert_eq!(r.info["coarse"], json!(true), "JS reliefBox coarse");
    assert!(r.info["edge"].as_f64().is_some_and(|x| near(x, 1.0)), "JS reliefBox edge 1");
    assert!(r.info["longest"].as_f64().is_some_and(|x| near(x, 1.0)), "JS reliefBox longest 1");
    let r = run(&q, "relief", json!({"pattern": "bumps", "size": 1, "depth": 0.05, "seed": 1, "lay": "uv"}));
    assert_eq!(r.notes, vec!["relief_uv"], "JS reliefNoUv note");
    assert_eq!(sh(&r.mesh), (4, 1, 4, 2), "JS reliefNoUv shape");
    let r = run(&c, "relief", json!({"pattern": "bumps", "size": 1, "depth": 0.05, "seed": 1, "lay": "uv"}));
    assert!(r.notes.is_empty() && near(av(&r.mesh).0, 6.0), "JS reliefBumpsUv unchanged");
    let r = run(&c, "relief", json!({"pattern": "knurl", "size": 1, "depth": 0.1, "sharp": 0, "seed": 1, "lay": "ball"}));
    assert!(r.info["ball"].is_object(), "JS reliefBall ball object");
    assert!(r.info["ball"]["adjust"].as_f64().is_some_and(|x| near(x, 0.360349523)), "JS reliefBall adjust");
    assert_eq!(r.info["ball"]["far"], json!(false));
    assert!(r.info["ball"]["periods"].as_f64().is_some_and(|x| near(x, 1.0)));
    let r = run(&c, "relief", json!({"pattern": "picture", "size": 0.5, "depth": 0.1, "lay": "box"}));
    assert_eq!(r.notes, vec!["relief_picture"], "JS reliefPicMissing note");
    assert!(near(av(&r.mesh).0, 6.0), "JS reliefPicMissing unchanged");
    let r =
        run_ref(&c, "relief", json!({"pattern": "picture", "size": 0.5, "depth": 0.1, "lay": "box"}), Some(&RefData::Loading), false, 0.0);
    assert!(r.notes.is_empty() && near(av(&r.mesh).0, 6.0), "JS reliefPicLoading no note, unchanged");
    let img = Picture { w: 4, h: 2, data: vec![0, 64, 128, 255, 255, 192, 128, 64, 10, 20, 30, 40, 200, 150, 100, 50] };
    let r = run_ref(
        &c,
        "relief",
        json!({"pattern": "picture", "size": 0.5, "depth": 0.1, "lay": "box"}),
        Some(&RefData::Picture(img)),
        false,
        0.0,
    );
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS reliefPic shape");
    assert!(near(av(&r.mesh).0, 6.805097) && near(av(&r.mesh).1.unwrap_or(0.0), 1.207882), "JS reliefPic area/volume");
    pos_near(&r.mesh, 0, [-0.53249, -0.53249, -0.03249], "JS reliefPic v0");
    assert!(r.notes.is_empty());

    // pattern
    let r = run(&c, "pattern", json!({"kind": "wireframe", "thickness": 0.05, "detail": 6, "section": "round", "join": false}));
    assert_eq!(sh(&r.mesh), (256, 432, 648, 432), "JS patWire shape");
    assert!(near(av(&r.mesh).0, 1.904302) && near(av(&r.mesh).1.unwrap_or(0.0), 0.019979), "JS patWire area/volume");
    assert_eq!(
        r.info["pattern"],
        json!({"estimate": 432, "tris": 432, "big": false, "slivers": 0, "open": 0, "pieces": 20, "joined": false}),
        "JS patWire info"
    );
    let r = run(&c, "pattern", json!({"kind": "wireframe", "thickness": 0.05, "detail": 6, "section": "round", "join": true}));
    assert!(r.notes.is_empty() && r.info["pattern"]["joined"] == json!(false), "JS patWireJoinNoManifold not joined, no note");
    let r = run(&c, "pattern", json!({"kind": "perforated", "thickness": 0.05, "detail": 6, "join": true, "wall": 0.02, "hole": 0.1}));
    assert_eq!(sh(&r.mesh), (160, 336, 504, 336), "JS patPerf shape");
    assert!(near(av(&r.mesh).0, 11.336739) && near(av(&r.mesh).1.unwrap_or(0.0), 0.202439), "JS patPerf area/volume");
    assert_eq!(r.info["pattern"]["pieces"], json!(1), "JS patPerf pieces 1");
    let r = run(&c, "pattern", json!({"kind": "balls", "thickness": 0.05, "detail": 6, "join": false}));
    assert_eq!(sh(&r.mesh), (112, 192, 288, 192), "JS patBalls shape");
    assert!(near(av(&r.mesh).0, 0.017784) && near(av(&r.mesh).1.unwrap_or(0.0), 0.00007), "JS patBalls area/volume");
    assert_eq!(r.info["pattern"]["pieces"], json!(8), "JS patBalls pieces 8");

    // weld
    let m = Mesh::from_lists(
        &[
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0005, 0.0, 0.0],
            [2.0005, 0.0, 0.0],
            [2.0005, 1.0, 0.0],
            [1.0005, 1.0, 0.0],
        ],
        &[vec![0, 1, 2, 3], vec![4, 5, 6, 7]],
    )
    .unwrap();
    assert_eq!(sh(&m), (8, 2, 8, 4), "JS weldBase shape");
    let r = run(&m, "weld", json!({"dist": 0.001}));
    assert_eq!(sh(&r.mesh), (6, 2, 7, 4), "JS weld shape");
    assert!(near(av(&r.mesh).0, 2.0005), "JS weld area 2.0005");
    let r = run(&m, "weld", json!({"dist": 0.00001}));
    assert_eq!(sh(&r.mesh), (8, 2, 8, 4), "JS weldTiny shape");
    assert!(near(av(&r.mesh).0, 2.0), "JS weldTiny area");

    // decimate
    let r = run(&c, "decimate", json!({"ratio": 0.5}));
    assert_eq!(sh(&r.mesh), (5, 6, 9, 6), "JS decHalf shape");
    assert!(near(av(&r.mesh).0, 3.236068) && near(av(&r.mesh).1.unwrap_or(0.0), 0.333333), "JS decHalf area/volume");
    pos_near(&r.mesh, 0, [-0.5, -0.5, 0.5], "JS decHalf v0");
    let a = r.mesh.to_arrays();
    assert_eq!(a.fi, vec![0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 1, 3, 2, 4, 2, 1, 4], "JS decHalf fi");
    let r = run(&c, "decimate", json!({"ratio": 1}));
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS decOne shape");
    assert_eq!(r.mesh.to_arrays().fi, vec![0, 3, 2, 1, 4, 5, 6, 7, 0, 1, 5, 4, 1, 2, 6, 5, 2, 3, 7, 6, 3, 0, 4, 7], "JS decOne fi");
    let r = run(&c, "decimate", json!({"ratio": 0.001}));
    assert_eq!(sh(&r.mesh), (4, 4, 6, 4), "JS decMin shape");
    assert!(near(av(&r.mesh).0, 2.0) && near(av(&r.mesh).1.unwrap_or(1.0), 0.0), "JS decMin area/volume");
    assert_eq!(r.mesh.to_arrays().fi, vec![0, 1, 2, 0, 2, 3, 0, 3, 2, 0, 2, 1], "JS decMin fi");

    // smooth
    let r = run(&c, "smooth", json!({"factor": 0.5, "repeat": 2}));
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS smooth shape");
    assert!(near(av(&r.mesh).0, 1.185185) && near(av(&r.mesh).1.unwrap_or(0.0), 0.087791), "JS smooth area/volume");
    pos_near(&r.mesh, 0, [-0.222222, -0.222222, 0.277778], "JS smooth v0");

    // lattice
    let mut disp: HashMap<(i32, i32, i32), [f64; 3]> = HashMap::new();
    disp.insert((0, 0, 0), [0.1, 0.2, 0.3]);
    disp.insert((1, 1, 1), [-0.1, 0.0, 0.0]);
    let cage = RefData::Lattice { res: [2, 2, 2], min: [-1.0, -1.0, -1.0], max: [1.0, 1.0, 1.0], disp };
    let r = run_ref(&c, "lattice", json!({"cage": "d2"}), Some(&cage), false, 0.0);
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS lattice shape");
    assert!(near(av(&r.mesh).0, 5.705428) && near(av(&r.mesh).1.unwrap_or(0.0), 0.91849), "JS lattice area/volume");
    pos_near(&r.mesh, 0, [-0.475, -0.44375, 0.084375], "JS lattice v0");
    pos_near(&r.mesh, 1, [0.5, -0.48125, 0.028125], "JS lattice v1");
    pos_near(&r.mesh, 7, [-0.51875, 0.5, 1.0], "JS lattice v7");
    let r = run(&c, "lattice", json!({"cage": "d2"}));
    assert_eq!(r.notes, vec!["lattice_cage"], "JS latticeNoRef note");
    assert!(near(av(&r.mesh).0, 6.0), "JS latticeNoRef unchanged");

    // curve
    let curve = RefData::Curve { pts: vec![[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]] };
    let r = run_ref(&q, "curve", json!({"curve": "d1", "axis": "x"}), Some(&curve), false, 0.0);
    assert_eq!(sh(&r.mesh), (4, 1, 4, 2), "JS curve shape");
    assert!(near(av(&r.mesh).0, 1.0), "JS curve area");
    pos_near(&r.mesh, 0, [0.0, 0.0, 0.0], "JS curve v0");
    pos_near(&r.mesh, 1, [0.707107, 0.707107, 0.0], "JS curve v1");
    pos_near(&r.mesh, 2, [0.0, 1.414214, 0.0], "JS curve v2");
    pos_near(&r.mesh, 3, [-0.707107, 0.707107, 0.0], "JS curve v3");
    let r = run(&q, "curve", json!({"curve": "d1", "axis": "x"}));
    assert_eq!(r.notes, vec!["curve_ref"], "JS curveNoRef note");

    // deform
    let r = run(&c, "deform", json!({"kind": "twist", "axis": "z", "angle": 90, "lo": 0, "hi": 1}));
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS twistZ shape");
    assert!(near(av(&r.mesh).0, 7.656854) && near(av(&r.mesh).1.unwrap_or(0.0), 0.333333), "JS twistZ area/volume");
    pos_near(&r.mesh, 4, [0.5, -0.5, 1.0], "JS twistZ v4");
    let r = run(&c, "deform", json!({"kind": "twist", "axis": "z", "angle": 90, "lo": 0.25, "hi": 0.75}));
    assert!(near(av(&r.mesh).0, 7.656854) && near(av(&r.mesh).1.unwrap_or(0.0), 0.333333), "JS twistZSub area/volume");
    let r = run(&c, "deform", json!({"kind": "twist", "axis": "z", "angle": 90, "lockA": true}));
    assert!(near(av(&r.mesh).0, 4.828427), "JS twistZLock area");
    pos_near(&r.mesh, 4, [-0.5, -0.5, 1.0], "JS twistZLock v4");
    let r = run(&c, "deform", json!({"kind": "bend", "axis": "x", "angle": 45, "lo": 0, "hi": 1}));
    assert!(near(av(&r.mesh).0, 5.749623) && near(av(&r.mesh).1.unwrap_or(0.0), 0.900316), "JS bendX area/volume");
    pos_near(&r.mesh, 1, [0.75387, 0.01937, 0.0], "JS bendX v1");
    let r = run(&c, "deform", json!({"kind": "taper", "axis": "z", "factor": 0.5}));
    assert!(near(av(&r.mesh).0, 4.342329) && near(av(&r.mesh).1.unwrap_or(0.0), 0.583333), "JS taperZ area/volume");
    pos_near(&r.mesh, 4, [-0.25, -0.25, 1.0], "JS taperZ v4");
    let r = run(&c, "deform", json!({"kind": "stretch", "axis": "x", "factor": 0.5}));
    assert!(near(av(&r.mesh).0, 6.232313) && near(av(&r.mesh).1.unwrap_or(0.0), 1.0), "JS stretchX area/volume");
    pos_near(&r.mesh, 1, [1.0, -0.408248, 0.0], "JS stretchX v1");
    let r = run(&c, "deform", json!({"kind": "stretch", "axis": "x", "factor": 0.5, "lo": 0.25, "hi": 0.75}));
    assert!(near(av(&r.mesh).0, 6.226185) && near(av(&r.mesh).1.unwrap_or(0.0), 1.034651), "JS stretchXLo area/volume");
    pos_near(&r.mesh, 1, [0.75, -0.408248, 0.0], "JS stretchXLo v1");
    let r = run(&q, "deform", json!({"kind": "twist", "axis": "z", "angle": 90}));
    assert_eq!(r.notes, vec!["deform_flat"], "JS twistFlat note");
    for params in [
        json!({"kind": "twist", "axis": "z", "angle": 0}),
        json!({"kind": "taper", "axis": "z", "factor": 1}),
        json!({"kind": "stretch", "axis": "x", "factor": 0}),
    ] {
        let r = run(&c, "deform", params);
        assert!(r.notes.is_empty() && near(av(&r.mesh).0, 6.0) && near(av(&r.mesh).1.unwrap_or(0.0), 1.0), "JS deform none no-op");
    }

    // shrinkwrap
    let tgt = plane();
    let ta = triangles_of(&tgt);
    let pos: Vec<f64> = ta.0.chunks(3).flat_map(|p| vec![p[0], p[1], p[2] + 0.5]).collect();
    let target = RefData::Object { pos, tri: ta.1 };
    let p0 = plane();
    let r = run_ref(&p0, "shrinkwrap", json!({"target": "d3", "offset": 0.1}), Some(&target), false, 0.0);
    assert_eq!(sh(&r.mesh), (4, 1, 4, 2), "JS shrink shape");
    pos_near(&r.mesh, 0, [-0.5, -0.5, 0.6], "JS shrink v0");
    pos_near(&r.mesh, 3, [-0.5, 0.5, 0.6], "JS shrink v3");
    let r = run(&p0, "shrinkwrap", json!({"target": "d3", "offset": 0.1}));
    assert_eq!(r.notes, vec!["shrinkwrap_target"], "JS shrinkNoRef note");
    pos_near(&r.mesh, 0, [-0.5, -0.5, 0.0], "JS shrinkNoRef unchanged");

    // boolean without a manifold: said once, mesh unchanged
    let r = run(&c, "boolean", json!({"op": "union", "target": "d3"}));
    assert_eq!(r.notes, vec!["boolean_later"], "JS boolNoManifold note");
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS boolNoManifold unchanged");
}

type Tri = [[f64; 3]; 3];
struct FakeBool;
impl BoolOps for FakeBool {
    fn join(&mut self, parts: &[Vec<Tri>]) -> Res<Vec<Tri>> {
        Ok(parts.concat())
    }
    fn cut(&mut self, keep: &[Tri], _cutters: &[Tri]) -> Res<Vec<Tri>> {
        Ok(keep.to_vec())
    }
    fn boolean(&mut self, op: &str, a: &[Tri], _b: &[Tri]) -> Res<Vec<Tri>> {
        if op == "intersect" {
            return Err(Error::Msg("no".into()));
        }
        Ok(a.to_vec())
    }
}

#[test]
fn modifiers_apply_boolean_trait() {
    let c = cube();
    let (pos, tri) = triangles_of(&c);
    let target = RefData::Object { pos, tri };
    let m = mod_of("boolean", json!({"op": "union", "target": "d3"}));
    // a fake manifold that hands back the left-hand triangles: fromTris welds and marks sharp edges above 30°
    let mut fb = FakeBool;
    let r = apply_mod(&c, &m, false, Some(&target), Some(&mut fb), 0.0).unwrap();
    // fromTris keeps the kernel's triangles: a triangulated cube (8 verts, 12 triangle faces, 18 edges)
    assert_eq!(sh(&r.mesh), (8, 12, 18, 12), "boolean union returns the triangulated cube");
    assert!(near(av(&r.mesh).0, 6.0) && near(av(&r.mesh).1.unwrap_or(0.0), 1.0), "boolean union area/volume");
    let sharp = (0..r.mesh.nh as i32).filter(|&h| r.mesh.edge_flag(h, FL_SHARP)).count();
    assert_eq!(sharp, 24, "fromTris marks a cube's 24 half-edges sharp");
    assert!(r.notes.is_empty());
    // no manifold but a target: boolean_later
    let r = apply_mod(&c, &m, false, Some(&target), None, 0.0).unwrap();
    assert_eq!(r.notes, vec!["boolean_later"], "no manifold note");
    // manifold but no target: boolean_target
    let mut fb = FakeBool;
    let r = apply_mod(&c, &m, false, None, Some(&mut fb), 0.0).unwrap();
    assert_eq!(r.notes, vec!["boolean_target"], "no target note");
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "no target unchanged");
    // the boolean itself failing: boolean_not_solid and the mesh unchanged
    let m2 = mod_of("boolean", json!({"op": "intersect", "target": "d3"}));
    let mut fb = FakeBool;
    let r = apply_mod(&c, &m2, false, Some(&target), Some(&mut fb), 0.0).unwrap();
    assert_eq!(r.notes, vec!["boolean_not_solid"], "boolean failure note");
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "boolean failure unchanged");
}

#[test]
fn modifiers_evaluate_oracle() {
    let q = quad();
    let mods = clean_mods(&json!([
        {"type": "scale", "params": {"factors": [2, 2, 2]}},
        {"type": "mirror", "params": {"x": true, "merge": false}},
        {"type": "subsurf", "params": {"levels": 1, "adaptive": false, "limit": false}}
    ]));
    let refs: HashMap<usize, RefData> = HashMap::new();
    let r = evaluate(&q, &mods, false, &refs, None, None, 0.0).unwrap();
    assert_eq!(sh(&r.mesh), (18, 8, 24, 16), "JS evalAll shape");
    assert!(near(av(&r.mesh).0, 8.0), "JS evalAll area");
    assert!(r.notes.is_empty(), "JS evalAll notes");
    assert_eq!(r.info, vec![json!({}), json!({}), json!({})], "JS evalAll info");
    let r = evaluate(&q, &mods, false, &refs, None, Some(1), 0.0).unwrap();
    assert_eq!(sh(&r.mesh), (8, 2, 8, 4), "JS evalUpTo1 shape");
    assert_eq!(r.info, vec![json!({}), json!({})], "JS evalUpTo1 info");
    let r = evaluate(&q, &mods, false, &refs, None, Some(0), 0.0).unwrap();
    assert_eq!(sh(&r.mesh), (4, 1, 4, 2), "JS evalUpTo0 shape");
    assert!(near(av(&r.mesh).0, 4.0), "JS evalUpTo0 area");
    assert_eq!(r.info, vec![json!({})], "JS evalUpTo0 info");
    let r = evaluate(&q, &mods, true, &refs, None, None, 0.0).unwrap();
    assert_eq!(sh(&r.mesh), (50, 32, 80, 64), "JS evalRender shape");
    assert!(near(av(&r.mesh).0, 8.0), "JS evalRender area");

    // flags: off, view=false but render=true, adaptive budget lowering recorded in info
    let mods2 = clean_mods(&json!([
        {"type": "scale", "on": false, "params": {"factors": [2, 2, 2]}},
        {"type": "smooth", "view": false, "render": true, "params": {"factor": 0.5, "repeat": 1}},
        {"type": "subsurf", "params": {"levels": 3, "adaptive": true}}
    ]));
    let r = evaluate(&q, &mods2, false, &refs, None, None, 500.0).unwrap();
    assert_eq!(sh(&r.mesh), (81, 64, 144, 128), "JS evalFlagsView shape");
    assert!(near(av(&r.mesh).0, 1.0), "JS evalFlagsView area");
    assert_eq!(r.info, vec![Value::Null, Value::Null, json!({})], "JS evalFlagsView info");
    let r = evaluate(&q, &mods2, true, &refs, None, None, 0.0).unwrap();
    assert_eq!(sh(&r.mesh), (25, 16, 40, 32), "JS evalFlagsRender shape");
    assert!(near(av(&r.mesh).0, 0.25), "JS evalFlagsRender area");
    assert_eq!(r.info, vec![Value::Null, json!({}), json!({})], "JS evalFlagsRender info");

    // a reference through the refs map: lattice
    let c = cube();
    let mut disp: HashMap<(i32, i32, i32), [f64; 3]> = HashMap::new();
    disp.insert((0, 0, 0), [0.1, 0.2, 0.3]);
    disp.insert((1, 1, 1), [-0.1, 0.0, 0.0]);
    let mut refs2: HashMap<usize, RefData> = HashMap::new();
    refs2.insert(0, RefData::Lattice { res: [2, 2, 2], min: [-1.0, -1.0, -1.0], max: [1.0, 1.0, 1.0], disp });
    let m3 = clean_mods(&json!([{"type": "lattice", "params": {"cage": "d2"}}]));
    let r = evaluate(&c, &m3, false, &refs2, None, None, 0.0).unwrap();
    assert_eq!(sh(&r.mesh), (8, 6, 12, 12), "JS evalRefLattice shape");
    assert!(near(av(&r.mesh).0, 5.705428) && near(av(&r.mesh).1.unwrap_or(0.0), 0.91849), "JS evalRefLattice area/volume");
    assert_eq!(r.info, vec![json!({})], "JS evalRefLattice info");
    pos_near(&r.mesh, 0, [-0.475, -0.44375, 0.084375], "JS evalRefLattice v0");
}

#[test]
fn mod_eval_helpers_oracle() {
    assert_eq!(INLINE_FACES, 40_000, "JS INLINE_FACES");
    assert_eq!(VIEW_FACES.to_vec(), vec![("high", 4_000_000), ("medium", 1_000_000), ("low", 300_000)], "JS VIEW_FACES");
    let c = cube();
    let (mesh, cage) = make_lattice(&c, [3.0, 3.0, 3.0], 0.05).unwrap();
    assert_eq!(sh(&mesh), (26, 24, 48, 48), "JS makeLattice cube shape");
    assert!(near(av(&mesh).0, 7.26) && mesh.info().closed, "JS makeLattice cube area 7.26 closed");
    assert_eq!(cage.res, [3, 3, 3], "JS makeLattice res");
    assert_eq!(cage.min, [-0.55, -0.55, -0.05], "JS makeLattice min");
    assert_eq!(cage.max, [0.55, 0.55, 1.05], "JS makeLattice max");
    assert_eq!(cage.ids.len(), 26, "JS makeLattice ids count");
    assert_eq!(
        [
            cage.ids.get("0,0,0").copied(),
            cage.ids.get("0,0,1").copied(),
            cage.ids.get("0,1,1").copied(),
            cage.ids.get("0,1,0").copied(),
            cage.ids.get("2,0,0").copied(),
            cage.ids.get("1,0,2").copied(),
            cage.ids.get("1,2,2").copied(),
            cage.ids.get("1,1,0").copied(),
            cage.ids.get("1,1,2").copied()
        ],
        [Some(0), Some(1), Some(2), Some(3), Some(4), Some(22), Some(23), Some(24), Some(25)],
        "JS makeLattice ids"
    );
    pos_near(&mesh, 0, [-0.55, -0.55, -0.05], "JS makeLattice p0");
    pos_near(&mesh, 25, [0.0, 0.0, 1.05], "JS makeLattice p25");
    let sharp = (0..mesh.nh as i32).filter(|&h| mesh.edge_flag(h, FL_SHARP)).count();
    assert_eq!(sharp, 96, "JS makeLattice all 96 half-edges sharp");

    let pl = make_primitive("plane", &PrimOpts { size: Some(2.0), ..Default::default() }).unwrap();
    let (m2, l2) = make_lattice(&pl, [4.0, 2.6, 8.0], 0.1).unwrap();
    assert_eq!(l2.res, [4, 3, 8], "JS makeLattice plane res");
    assert_eq!(l2.min, [-1.2, -1.2, -0.2], "JS makeLattice plane min");
    assert_eq!(l2.max, [1.2, 1.2, 0.2], "JS makeLattice plane max");
    assert_eq!((m2.info().verts, m2.info().faces), (84, 82), "JS makeLattice plane counts");
    assert!(near(m2.info().area, 15.36) && l2.ids.len() == 84, "JS makeLattice plane area/ids");

    // cleanLattice
    let good = json!({
        "res": [3, 3, 3], "min": [-0.55, -0.55, -0.05], "max": [0.55, 0.55, 1.05],
        "ids": {"0,0,0": 0, "2,2,2": 25, "1,0,0": 1, "bad": 2, "3,0,0": 3, "0,0,0x": 4, "0,1,1": 9999, "0,1,2": 8}
    });
    let cl = clean_lattice(&good, Some(&mesh)).unwrap();
    assert_eq!(cl.res, [3, 3, 3], "JS cleanLattice res");
    assert_eq!(cl.min, [-0.55, -0.55, -0.05]);
    assert_eq!(cl.max, [0.55, 0.55, 1.05]);
    let mut got: Vec<(String, i32)> = cl.ids.iter().map(|(k, v)| (k.clone(), *v)).collect();
    got.sort();
    assert_eq!(got, vec![("0,0,0".into(), 0), ("0,1,2".into(), 8), ("1,0,0".into(), 1), ("2,2,2".into(), 25)], "JS cleanLattice ids");
    let no_mesh = clean_lattice(&good, None).unwrap();
    assert!(no_mesh.ids.is_empty(), "JS cleanLattice without a mesh keeps no ids");
    assert!(
        clean_lattice(&json!({"res": [3, 3], "min": [0, 0, 0], "max": [1, 1, 1], "ids": {}}), Some(&mesh)).is_none(),
        "res length 2 refused"
    );
    assert!(
        clean_lattice(&json!({"res": [3, 3, 9], "min": [0, 0, 0], "max": [1, 1, 1], "ids": {}}), Some(&mesh)).is_none(),
        "res 9 refused"
    );
    assert!(
        clean_lattice(&json!({"res": [3, 3, 3], "min": [0, 0, 1e8], "max": [1, 1, 1], "ids": {}}), Some(&mesh)).is_none(),
        "min 1e8 refused"
    );
    assert!(clean_lattice(&json!({"res": [3, 3, 3], "min": [0, 0, 0], "max": [1, 1, 1]}), Some(&mesh)).is_none(), "missing ids refused");
    let rnd = clean_lattice(&json!({"res": [3.4, 2.6, 8.2], "min": [0, 0, 0], "max": [1, 1, 1], "ids": {}}), Some(&mesh)).unwrap();
    assert_eq!(rnd.res, [3, 3, 8], "JS cleanLattice rounds res");
    let fv = clean_lattice(&json!({"res": [2, 2, 2], "min": [0, 0, 0], "max": [1, 1, 1], "ids": {"0,0,0": 1.5, "1,1,1": 1}}), Some(&mesh))
        .unwrap();
    assert_eq!(fv.ids.len(), 1, "JS cleanLattice float vertex id skipped");
    assert_eq!(fv.ids.get("1,1,1").copied(), Some(1));
    let sv = clean_lattice(&json!({"res": [2, 2, 2], "min": [0, 0, 0], "max": [1, 1, 1], "ids": {"0,0,0": "1", "1,1,1": 1}}), Some(&mesh))
        .unwrap();
    assert_eq!(sv.ids.len(), 1, "JS cleanLattice string vertex id skipped");
    let neg = clean_lattice(&json!({"res": [2, 2, 2], "min": [0, 0, 0], "max": [1, 1, 1], "ids": {"0,0,0": -1}}), Some(&mesh)).unwrap();
    assert!(neg.ids.is_empty(), "JS cleanLattice negative vertex id skipped");
}
