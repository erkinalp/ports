//! Oracle from node with app/mesh/relief.js, app/mesh.js and app/mesh/primitives.js at modelcraft-v0.14.0.
use cc_m3d::mesh_modifiers::clean_params;
use cc_m3d::mesh_primitives::{PrimOpts, make_primitive};
use cc_m3d::mesh_relief::{
    PATTERNS, Picture, ball_face, ball_plan, coarse_limit, edge_lengths, height, levels_for, period, relief, sample_picture,
};
use serde_json::json;

fn cube() -> cc_m3d::mesh_ws::Mesh {
    make_primitive("cube", &PrimOpts { size: Some(1.0), ..Default::default() }).unwrap()
}
fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * (1.0 + b.abs())
}
fn img() -> Picture {
    Picture { w: 4, h: 2, data: vec![0, 64, 128, 255, 255, 192, 128, 64, 10, 20, 30, 40, 200, 150, 100, 50] }
}

#[test]
fn relief_oracle() {
    assert_eq!(PATTERNS.to_vec(), vec!["grooves", "knurl", "honeycomb", "bumps", "cells", "bricks", "picture"]);
    assert_eq!(period("grooves"), [1.0, 1.0]);
    assert_eq!(period("honeycomb"), [1.0, 1.7320508075688772]);
    assert_eq!(period("cells"), [8.0, 8.0]);
    assert!((period("bricks")[1] - 2.0 / 3.0).abs() < 1e-15);
    let m = cube();
    let (mean, longest) = edge_lengths(&m);
    assert_eq!((mean, longest), (1.0, 1.0), "JS edgeLengths 1/1");
    assert_eq!(coarse_limit("grooves", 1.0), 0.5, "JS coarse grooves");
    assert_eq!(coarse_limit("picture", 1.0), 0.03125, "JS coarse picture");
    assert_eq!(coarse_limit("bricks", 1.0), 0.125, "JS coarse bricks");
    assert_eq!(coarse_limit("honeycomb", 1.0), 0.25, "JS coarse honeycomb");
    assert_eq!(coarse_limit("bumps", 1.0), 0.5, "JS coarse bumps");
    let lv = [
        levels_for(0.5, "bricks", 1.0, 6.0),
        levels_for(0.2, "bricks", 1.0, 6.0),
        levels_for(0.05, "bricks", 1.0, 6.0),
        levels_for(0.01, "picture", 1.0, 6.0),
        levels_for(0.03, "picture", 1.0, 6.0),
        levels_for(0.02, "bricks", 1.0, 100000.0),
        levels_for(0.02, "grooves", 1.0, 6.0),
    ];
    assert_eq!(lv, [3, 2, 1, 1, 1, 1, 1], "JS levelsFor 3/2/1/1/1/1/1");
    let bf = ball_face(0.3, -0.5, 0.8, 0, 1.0, 2.0);
    assert!(near(bf[0], -0.48995732625372856, 1e-12) && near(bf[1], 3.9948476398435457, 1e-12), "JS ballFace 1: {bf:?}");
    let bf2 = ball_face(-0.2, 0.4, -0.7, 1, -1.0, 0.5);
    assert!(near(bf2[0], -0.13312602457546263, 1e-12) && near(bf2[1], 0.6245228861991272, 1e-12), "JS ballFace 2: {bf2:?}");
    // height per pattern, seeds 3, sharp 0/0.5/0.75/1
    let cases: [(&str, [f64; 4]); 6] = [
        ("grooves", [0.19999999999999996, 0.9571428571428571, 0.5, 1.0]),
        ("knurl", [0.19999999999999996, 0.0, 0.0, 0.0]),
        ("honeycomb", [1.0, 1.0, 0.0, 1.0]),
        ("bumps", [0.0, 1.0, 1.0, 1.0]),
        ("cells", [0.9356782484473622, 0.8999546771474518, 1.0, 1.0]),
        ("bricks", [1.0, 1.0, 1.0, 0.0]),
    ];
    let uv = [[0.1, 0.2, 0.0], [0.37, 0.61, 0.5], [1.25, -0.4, 0.75], [3.3, 2.7, 1.0]];
    for (pat, want) in cases {
        for i in 0..4 {
            let got = height(pat, uv[i][0], uv[i][1], uv[i][2], 3, None);
            assert!(near(got, want[i], 1e-12), "JS height {pat} #{i}: {got} vs {}", want[i]);
        }
    }
    let im = img();
    for (i, want) in [0.6775686274509803, 0.5019607843137255, 0.9338375350140058, 1.0].iter().enumerate() {
        let sharp = [0.0, 0.0, 0.5, 0.9][i];
        let (u, v) = [(0.1, 0.2), (0.5, 0.5), (0.9, 0.8), (1.3, 0.1)][i];
        let got = height("picture", u, v, sharp, 1, Some(&im));
        assert!(near(got, *want, 1e-12), "JS height picture #{i}: {got} vs {want}");
    }
    for (i, want) in
        [0.5627450980392157, 0.6775686274509803, 0.5019607843137255, 0.7277647058823531, 0.7619215686274512, 0.5009803921568627]
            .iter()
            .enumerate()
    {
        let (u, v) = [(0.0, 0.0), (0.1, 0.2), (0.5, 0.5), (0.9, 0.8), (1.3, 1.1), (0.25, 0.75)][i];
        let got = sample_picture(&im, u, v);
        assert!(near(got, *want, 1e-12), "JS samplePicture #{i}: {got} vs {want}");
    }
    let b = m.bounds().unwrap();
    let bp = ball_plan(&m, &b, 0.05);
    assert_eq!(bp.c, [0.0, 0.0, 0.5]);
    assert!(near(bp.r, 0.8660254037844385, 1e-12), "JS ballPlan R");
    assert!(near(bp.size, 0.0503833156731727, 1e-12), "JS ballPlan size");
    assert_eq!(bp.periods, 27.0);
    assert!(near(bp.adjust, 0.007666313463454033, 1e-12), "JS ballPlan adjust");
    assert!(!bp.far, "JS ballPlan far false");
    // box lay knurl
    let p =
        clean_params("relief", &json!({"pattern":"knurl","size":0.05,"depth":0.01,"sharp":0,"angle":30,"lay":"box","seed":2,"image":""}));
    let r = relief(&m, &p, None);
    assert_eq!((r.edge, r.longest, r.no_uv), (1.0, 1.0, false));
    let inf = r.mesh.info();
    assert_eq!((inf.verts, inf.faces, inf.tris), (8, 6, 12));
    assert!(near(inf.area, 6.044493082068285, 1e-9), "JS relief box_knurl area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 1.0111423387971052, 1e-9), "JS relief box_knurl volume");
    let p0 = r.mesh.pos(0);
    assert!(
        near(p0[0], -0.5024673, 1e-6) && near(p0[1], -0.5024673, 1e-6) && near(p0[2], -0.0024673, 1e-6),
        "JS relief box_knurl v0 {p0:?}"
    );
    let p1 = r.mesh.pos(1);
    assert!(near(p1[0], 0.5012336, 1e-6) && near(p1[2], -0.0012336, 1e-6), "JS relief box_knurl v1 {p1:?}");
    // box lay bricks sharp negative depth
    let p = clean_params(
        "relief",
        &json!({"pattern":"bricks","size":0.06,"depth":-0.02,"sharp":0.5,"angle":-15,"lay":"box","seed":1,"image":""}),
    );
    let r = relief(&m, &p, None);
    let inf = r.mesh.info();
    assert!(near(inf.area, 5.862502604869333, 1e-9), "JS relief box_bricks_sharp area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 0.9657623254972608, 1e-9), "JS relief box_bricks_sharp volume");
    let p2 = r.mesh.pos(2);
    assert!(near(p2[0], 0.5, 1e-6) && near(p2[1], 0.5, 1e-6) && near(p2[2], 0.0, 1e-6), "JS relief box_bricks_sharp v2 {p2:?}");
    let p0 = r.mesh.pos(0);
    assert!(near(p0[0], -0.496151, 1e-6) && near(p0[2], 0.003849, 1e-6), "JS relief box_bricks_sharp v0 {p0:?}");
    // ball lay knurl: unlucky collision gives no movement on the cube
    let p =
        clean_params("relief", &json!({"pattern":"knurl","size":0.08,"depth":0.015,"sharp":0,"angle":0,"lay":"ball","seed":1,"image":""}));
    let r = relief(&m, &p, None);
    let ball = r.ball.unwrap();
    assert!(near(ball.adjust, 0.0002570023350463302, 1e-12) && !ball.far && ball.periods == 17.0, "JS relief ball info");
    let inf = r.mesh.info();
    assert!((inf.area - 6.0).abs() < 1e-12 && (inf.volume.unwrap_or(0.0) - 1.0).abs() < 1e-12, "JS relief ball area 6 volume 1");
    // uv lay honeycomb
    let p =
        clean_params("relief", &json!({"pattern":"honeycomb","size":0.1,"depth":0.02,"sharp":0,"angle":0,"lay":"uv","seed":1,"image":""}));
    let r = relief(&m, &p, None);
    let inf = r.mesh.info();
    assert!(near(inf.area, 6.280328129211018, 1e-9), "JS relief uv_honeycomb area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 1.0708943491084975, 1e-9), "JS relief uv_honeycomb volume");
    let p0 = r.mesh.pos(0);
    assert!(near(p0[0], -0.511547, 1e-6) && near(p0[2], -0.011547, 1e-6), "JS relief uv_honeycomb v0 {p0:?}");
    // picture lay box with image
    let p =
        clean_params("relief", &json!({"pattern":"picture","size":0.1,"depth":0.02,"sharp":0,"angle":0,"lay":"box","seed":1,"image":""}));
    let r = relief(&m, &p, Some(&im));
    let inf = r.mesh.info();
    assert!(near(inf.area, 6.156965878787456, 1e-9), "JS relief picture_box area {}", inf.area);
    assert!(near(inf.volume.unwrap_or(0.0), 1.0394970103267347, 1e-9), "JS relief picture_box volume");
    let p0 = r.mesh.pos(0);
    assert!(near(p0[0], -0.506498, 1e-6) && near(p0[2], -0.006498, 1e-6), "JS relief picture_box v0 {p0:?}");
    // uv lay without UVs: unchanged, noUV true
    let plane = make_primitive("plane", &PrimOpts { size: Some(1.0), ..Default::default() }).unwrap();
    let p = clean_params("relief", &json!({"pattern":"knurl","size":0.1,"depth":0.01,"sharp":0,"angle":0,"lay":"uv","seed":1,"image":""}));
    let mut plane_no_uv = plane.clone_mesh();
    plane_no_uv.remove_attr("uv");
    let r = relief(&plane_no_uv, &p, None);
    assert!(r.no_uv, "JS plane noUV");
    assert_eq!(r.mesh.info().area, 1.0, "JS plane unchanged");
    // box lay grooves on plane
    let p =
        clean_params("relief", &json!({"pattern":"grooves","size":0.1,"depth":0.01,"sharp":0,"angle":0,"lay":"box","seed":1,"image":""}));
    let mut plane_no_uv2 = plane.clone_mesh();
    plane_no_uv2.remove_attr("uv");
    let r = relief(&plane_no_uv2, &p, None);
    let p0 = r.mesh.pos(0);
    assert!(p0 == [-0.5, -0.5, 0.0], "JS plane_box v0 square corners, got {p0:?}");
    // picture without image: unchanged
    let p =
        clean_params("relief", &json!({"pattern":"picture","size":0.1,"depth":0.02,"sharp":0,"angle":0,"lay":"box","seed":1,"image":""}));
    let r = relief(&m, &p, None);
    assert_eq!(r.mesh.info().area, 6.0, "JS picture no image unchanged");
}
