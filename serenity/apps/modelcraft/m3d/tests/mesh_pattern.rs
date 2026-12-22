//! Oracle from node with app/mesh/pattern-skin.js, app/mesh.js and app/mesh/primitives.js at modelcraft-v0.14.0.
use cc_m3d::mesh_modifiers::clean_params;
use cc_m3d::mesh_pattern::{FACE_LIMIT, JOIN_LIMIT, PATTERN_KINDS, dual_of, estimate, faces_of, merge_flat, pattern};
use cc_m3d::mesh_primitives::{PrimOpts, make_primitive};
use cc_m3d::mesh_ws::Mesh;
use serde_json::json;

fn prim(name: &str, size: f64, x: Option<f64>, y: Option<f64>) -> Mesh {
    make_primitive(name, &PrimOpts { size: Some(size), x, y, ..Default::default() }).unwrap()
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * (1.0 + b.abs())
}
fn run(m: &Mesh, params: serde_json::Value) -> cc_m3d::mesh_pattern::PatternOut {
    pattern(m, &params, None).unwrap()
}

#[test]
fn pattern_oracle() {
    assert_eq!(PATTERN_KINDS.to_vec(), vec!["wireframe", "perforated", "honeycomb", "balls"]);
    assert_eq!((FACE_LIMIT, JOIN_LIMIT), (400000, 3000));
    let cube = prim("cube", 1.0, None, None);
    let src = faces_of(&cube);
    assert_eq!(src.p[0], [-0.5, -0.5, 0.0]);
    assert_eq!(src.polys[0], vec![0, 3, 2, 1]);
    assert_eq!(src.polys[5], vec![3, 0, 4, 7]);
    let mf = merge_flat(&src.p, &src.polys, 10.0);
    assert_eq!(mf.len(), 6, "JS cube mergeFlat 6");
    assert!(mf.iter().all(|f| f.len() == 4), "JS cube mergeFlat 4s");
    assert_eq!(mf[0], vec![0, 3, 2, 1], "JS cube mergeFlat first");
    let dual = dual_of(&src.p, &src.polys);
    assert_eq!(dual.p.len(), 6);
    assert_eq!(dual.p[0], [0.0, 0.0, 0.0]);
    assert_eq!(dual.p[1], [0.0, 0.0, 1.0]);
    assert_eq!(dual.p[2], [0.0, -0.5, 0.5]);
    assert_eq!(dual.polys.len(), 8, "JS cube dual 8 cells");
    assert_eq!(dual.polys[0], vec![2, 5, 0]);
    assert_eq!(dual.polys[7], vec![4, 5, 1]);
    assert_eq!(dual.polys.iter().map(|c| c.len()).collect::<Vec<_>>(), vec![3, 3, 3, 3, 3, 3, 3, 3]);
    let grid = prim("grid", 1.0, Some(2.0), Some(1.0));
    let gsrc = faces_of(&grid);
    let gmf = merge_flat(&gsrc.p, &gsrc.polys, 10.0);
    assert_eq!(gmf.len(), 1, "JS grid mergeFlat 1");
    assert_eq!(gmf[0].len(), 6, "JS grid mergeFlat 6-vertex border");
    let gd = dual_of(&gsrc.p, &gsrc.polys);
    assert_eq!(gd.polys.len(), 0, "JS grid dual no cells");
    // wire_round
    let p = clean_params("pattern", &json!({"kind":"wireframe","thickness":0.05,"detail":6,"section":"round"}));
    let est = estimate(&cube, &cc_m3d::mesh_pattern::pattern_params(&p));
    assert_eq!((est.tris, est.pieces, est.struts), (432, 20, 12), "JS wire_round est");
    let r = run(&cube, p);
    assert_eq!(
        (r.info.estimate, r.info.tris, r.info.big, r.info.slivers, r.info.open, r.info.pieces, r.info.joined),
        (432, 432, false, 0, 0, 20, false)
    );
    assert!(r.notes.is_empty(), "JS wire_round notes empty");
    let inf = r.mesh.info();
    assert_eq!(
        (inf.verts, inf.faces, inf.edges, inf.boundary, inf.closed, inf.tris),
        (256, 432, 648, 0, true, 432),
        "JS wire_round counts"
    );
    assert!(near(inf.area, 1.9043019880137697), "JS wire_round area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 0.0199794902298926), "JS wire_round volume");
    assert!(
        near(r.mesh.pos(0)[0], -0.5) && near(r.mesh.pos(0)[1], -0.5) && near(r.mesh.pos(0)[2], -0.025),
        "JS wire_round v0 {:?}",
        r.mesh.pos(0)
    );
    assert!(near(r.mesh.pos(2)[0], -0.5216506) && near(r.mesh.pos(2)[2], -0.0125), "JS wire_round v2 {:?}", r.mesh.pos(2));
    // wire_square
    let p = clean_params("pattern", &json!({"kind":"wireframe","thickness":0.05,"detail":6,"section":"square"}));
    let r = run(&cube, p);
    assert_eq!((r.info.tris, r.info.pieces), (240, 20), "JS wire_square info");
    let inf = r.mesh.info();
    assert_eq!((inf.verts, inf.faces, inf.edges, inf.closed), (160, 240, 360, true), "JS wire_square counts");
    assert!(near(inf.area, 2.7300000000000075), "JS wire_square area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 0.03337500000000008), "JS wire_square volume");
    assert!(near(r.mesh.pos(0)[0], -0.525) && near(r.mesh.pos(0)[2], -0.025), "JS wire_square v0 {:?}", r.mesh.pos(0));
    // wire_outline
    let p = clean_params("pattern", &json!({"kind":"wireframe","thickness":0.04,"detail":6,"outline":true,"coplanar":10}));
    let r = run(&cube, p);
    let inf = r.mesh.info();
    assert_eq!((r.info.tris, inf.verts, inf.faces), (432, 256, 432), "JS wire_outline counts");
    assert!(near(inf.area, 1.5067532723287995), "JS wire_outline area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 0.012723652160604455), "JS wire_outline volume");
    // balls
    let p = clean_params("pattern", &json!({"kind":"balls","thickness":0.05,"detail":6,"ball":0.08,"struts":false}));
    let r = run(&cube, p);
    assert_eq!((r.info.tris, r.info.pieces, r.info.open), (192, 8, 0), "JS balls info");
    let inf = r.mesh.info();
    assert_eq!((inf.verts, inf.faces, inf.edges, inf.closed), (112, 192, 288, true), "JS balls counts");
    assert!(near(inf.area, 0.12646273179526904), "JS balls area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 0.0013302150202128605), "JS balls volume");
    assert!(near(r.mesh.pos(0)[2], 0.04), "JS balls v0 {:?}", r.mesh.pos(0));
    // balls with struts
    let p = clean_params("pattern", &json!({"kind":"balls","thickness":0.03,"detail":6,"ball":0.05,"struts":true}));
    let r = run(&cube, p);
    assert_eq!((r.info.tris, r.info.pieces), (432, 20), "JS balls_struts info");
    let inf = r.mesh.info();
    assert!(near(inf.area, 1.1434291161488235), "JS balls_struts area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 0.007339565297073153), "JS balls_struts volume");
    assert!(near(r.mesh.pos(0)[2], -0.015), "JS balls_struts v0");
    // perforated
    let p = clean_params("pattern", &json!({"kind":"perforated","thickness":0.02,"detail":6,"wall":0.1,"hole":0.2}));
    let r = run(&cube, p);
    assert_eq!((r.info.tris, r.info.pieces, r.info.slivers, r.info.open), (336, 1, 0, 0), "JS perforated info");
    let inf = r.mesh.info();
    assert_eq!((inf.verts, inf.faces, inf.edges, inf.closed), (160, 336, 504, true), "JS perforated counts");
    assert!(near(inf.area, 11.441824619260531), "JS perforated area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 0.08359625962408157), "JS perforated volume");
    assert!(near(r.mesh.pos(0)[0], -0.5) && near(r.mesh.pos(4)[0], -0.488453), "JS perforated v4 {:?}", r.mesh.pos(4));
    // perforated dual
    let p = clean_params("pattern", &json!({"kind":"perforated","thickness":0.02,"detail":6,"wall":0.1,"hole":0.2,"dual":true}));
    let r = run(&cube, p);
    assert_eq!((r.info.tris, r.info.pieces, r.info.slivers), (432, 1, 0), "JS perforated_dual info");
    let inf = r.mesh.info();
    assert_eq!((inf.verts, inf.faces, inf.edges), (204, 432, 648), "JS perforated_dual counts");
    assert!(near(inf.area, 2.9532507808274437), "JS perforated_dual area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 0.021623607154447607), "JS perforated_dual volume");
    assert!(near(r.mesh.pos(0)[1], -0.5) && near(r.mesh.pos(0)[2], 0.5), "JS perforated_dual v0");
    // honeycomb
    let p = clean_params("pattern", &json!({"kind":"honeycomb","thickness":0.02,"detail":6,"wall":0.15}));
    let r = run(&cube, p);
    assert_eq!((r.info.tris, r.info.slivers), (144, 0), "JS honeycomb info");
    let inf = r.mesh.info();
    assert_eq!((inf.verts, inf.faces, inf.edges), (64, 144, 216), "JS honeycomb counts");
    assert!(near(inf.area, 3.476361036179279), "JS honeycomb area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 0.023381305708971362), "JS honeycomb volume");
    assert!(near(r.mesh.pos(8)[0], -0.425) && near(r.mesh.pos(8)[1], -0.425), "JS honeycomb v8 {:?}", r.mesh.pos(8));
    // honeycomb dual
    let p = clean_params("pattern", &json!({"kind":"honeycomb","thickness":0.02,"detail":6,"wall":0.15,"dual":true}));
    let r = run(&cube, p);
    let inf = r.mesh.info();
    assert_eq!((r.info.tris, inf.verts, inf.faces), (144, 60, 144), "JS honeycomb_dual counts");
    assert!(near(inf.area, 2.1640364473506324), "JS honeycomb_dual area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 0.014763260436415808), "JS honeycomb_dual volume");
    // grid perforated / honeycomb: open edges counted
    let p = clean_params("pattern", &json!({"kind":"perforated","thickness":0.01,"detail":6,"wall":0.15,"hole":0.2}));
    let r = run(&grid, p);
    assert_eq!((r.info.tris, r.info.open, r.info.pieces), (60, 12, 1), "JS perf_grid info");
    let inf = r.mesh.info();
    assert_eq!((inf.verts, inf.faces, inf.edges, inf.boundary, inf.closed), (36, 60, 96, 12, false), "JS perf_grid counts");
    assert!(near(inf.area, 1.94621165708246), "JS perf_grid area {}", inf.area);
    assert!(inf.volume.is_none(), "JS perf_grid open volume");
    assert!(near(r.mesh.pos(6)[2], -0.01), "JS perf_grid v6");
    let p = clean_params("pattern", &json!({"kind":"honeycomb","thickness":0.01,"detail":6,"wall":0.15}));
    let r = run(&grid, p);
    assert_eq!((r.info.tris, r.info.open), (36, 12), "JS honey_grid info");
    let inf = r.mesh.info();
    assert_eq!((inf.verts, inf.faces, inf.edges), (24, 36, 60), "JS honey_grid counts");
    assert!(near(inf.area, 0.5890000000000002), "JS honey_grid area {}", inf.area);
    // pieces note over JOIN_LIMIT (grid 40x40 wireframe)
    let big = prim("grid", 1.0, Some(40.0), Some(40.0));
    let p = clean_params(
        "pattern",
        &json!({"kind":"wireframe","thickness":0.01,"detail":6,"section":"round","join":true,"outline":false,"coplanar":10,"allow":false}),
    );
    let r = run(&big, p);
    assert_eq!(r.notes, vec!["pattern_pieces".to_string()], "JS pieces note");
    assert_eq!((r.info.estimate, r.info.tris, r.info.pieces, r.info.joined), (105944, 105944, 4961, false), "JS pieces info");
    assert_eq!(r.mesh.info().tris, 105944, "JS pieces mesh tris");
}
