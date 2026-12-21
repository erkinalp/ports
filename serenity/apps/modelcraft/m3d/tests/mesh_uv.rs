//! Oracle from node with app/mesh/uv.js, app/mesh.js and app/mesh/primitives.js at modelcraft-v0.14.0: seams, islands,
//! unwrap (conformal/angle, packed or not), projections, bestAngle, uvIslands, pack (margins and exact gap), stretch,
//! overlaps, trisOverlap, checkSet, copyFirstToSecond, removeSecondSet and makeSecondSet.
use cc_m3d::mesh_primitives::{PrimOpts, make_primitive};
use cc_m3d::mesh_uv::{
    SECOND, best_angle, check_set, clear_seams, copy_first_to_second, islands, make_second_set, mark_seams, overlaps, pack, project_box,
    project_cylinder, project_sphere, project_view, remove_second_set, seams_from_islands, seams_from_sharp, stretch, tris_overlap, unwrap,
    uv_islands,
};
use cc_m3d::mesh_ws::{FL_SEAM, Mesh};

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-5 * (1.0 + b.abs())
}
fn cube() -> Mesh {
    make_primitive("cube", &PrimOpts { size: Some(1.0), ..Default::default() }).unwrap()
}
fn grid(x: f64, y: f64) -> Mesh {
    make_primitive("grid", &PrimOpts { size: Some(1.0), x: Some(x), y: Some(y), ..Default::default() }).unwrap()
}
fn cyl() -> Mesh {
    make_primitive("cylinder", &PrimOpts { r: Some(0.5), h: Some(1.0), segs: Some(6.0), ..Default::default() }).unwrap()
}
fn ico() -> Mesh {
    make_primitive("icosphere", &PrimOpts { r: Some(1.0), subdiv: Some(1.0), ..Default::default() }).unwrap()
}
fn seam_flags(m: &Mesh) -> usize {
    (0..m.nh as i32).filter(|&h| m.edge_flag(h, FL_SEAM)).count()
}
struct UvSum {
    sum: f64,
    sq: f64,
    first: Vec<[f64; 2]>,
}
fn uv_sum(m: &Mesh, layer: &str) -> Option<UvSum> {
    let a = m.attr_array(layer)?;
    let (mut s, mut s2) = (0.0_f64, 0.0_f64);
    let mut first = Vec::new();
    for h in 0..m.nh {
        let u = a.get(h * 2).copied().unwrap_or(0.0);
        let v = a.get(h * 2 + 1).copied().unwrap_or(0.0);
        if u.is_nan() || v.is_nan() {
            continue;
        }
        s += u + v * 1.37;
        s2 += u * u + v * v;
        if h < 8 {
            first.push([u, v]);
        }
    }
    Some(UvSum { sum: s, sq: s2, first })
}
fn check_uv(m: &Mesh, layer: &str, sum: f64, sq: f64, first: &[[f64; 2]; 8], what: &str) {
    let u = uv_sum(m, layer).unwrap_or(UvSum { sum: f64::NAN, sq: f64::NAN, first: vec![] });
    assert!(near(u.sum, sum), "{what} sum {} vs {sum}", u.sum);
    assert!(near(u.sq, sq), "{what} sq {} vs {sq}", u.sq);
    for (i, w) in first.iter().enumerate() {
        let g = u.first.get(i).copied().unwrap_or([f64::NAN, f64::NAN]);
        assert!(near(g[0], w[0]) && near(g[1], w[1]), "{what} uv{i} {g:?} vs {w:?}");
    }
}

#[test]
fn uv_oracle() {
    // ---- seams ----
    {
        let mut m = cube();
        assert_eq!(mark_seams(&mut m, &[0, 4], true), 2, "JS mark");
        assert_eq!(seam_flags(&m), 4, "JS markFlags");
        assert_eq!(clear_seams(&mut m), 2, "JS clear");
        assert_eq!(seam_flags(&m), 0, "JS clearFlags");
        let mut c = cyl();
        assert_eq!(seams_from_sharp(&mut c, 30.0), 18, "JS sharpCyl");
        let mut c2 = cyl();
        assert_eq!(seams_from_sharp(&mut c2, 60.0), 15, "JS sharpCyl60");
        let mut g = grid(2.0, 2.0);
        let hh = g.outgoing_ro(4).into_iter().find(|&x| g.half_edge_twin(x) >= 0).unwrap();
        let [u, v] = g.uv(hh).unwrap();
        let _ = g.set_attr("uv", hh, &[u + 0.3, v]);
        assert_eq!(seams_from_islands(&mut g, "uv"), 2, "JS fromIslands");
        assert_eq!(seam_flags(&g), 4, "JS fromIslandsWhich");
        let mut m2 = cube();
        assert_eq!(seams_from_islands(&mut m2, "uv"), 12, "JS fromIslandsNone");
    }
    // ---- islands ----
    {
        let c = cube();
        let isl = islands(&c, None, false);
        assert_eq!(isl.len(), 1, "JS islCube count");
        assert_eq!(isl[0].faces, vec![0, 5, 4, 3, 2, 1], "JS islCube faces");
        assert_eq!((isl[0].n_w, isl[0].closed), (8, true), "JS islCube nW/closed");
        assert!(isl[0].boundary.iter().all(|x| *x == 0), "JS islCube boundary");
        let mut cs = cube();
        seams_from_sharp(&mut cs, 30.0);
        let isl = islands(&cs, None, false);
        assert_eq!(isl.len(), 6, "JS islCubeSeam count");
        for (i, isl_i) in isl.iter().enumerate() {
            assert_eq!(isl_i.faces, vec![i as i32], "JS islCubeSeam faces {i}");
            assert_eq!((isl_i.n_w, isl_i.closed), (4, false), "JS islCubeSeam nW/closed {i}");
            assert_eq!(isl_i.boundary, vec![1, 1, 1, 1], "JS islCubeSeam boundary {i}");
        }
        let g = grid(2.0, 2.0);
        let isl = islands(&g, None, false);
        assert_eq!(isl.len(), 1, "JS islGrid count");
        assert_eq!(isl[0].faces, vec![0, 1, 2, 3], "JS islGrid faces");
        assert_eq!(isl[0].n_w, 9, "JS islGrid nW");
        assert_eq!(isl[0].boundary, vec![1, 1, 0, 1, 1, 1, 1, 1, 1], "JS islGrid boundary");
        assert!(!isl[0].closed);
        let isl = islands(&g, Some(&[0, 1]), false);
        assert_eq!((isl.len(), isl[0].n_w, isl[0].closed), (1, 6, false), "JS islGridSub");
        assert_eq!(isl[0].boundary, vec![1, 1, 1, 1, 1, 1], "JS islGridSub boundary");
    }
    // ---- unwrap ----
    {
        let mut m = cube();
        let r = unwrap(&mut m, None, "conformal", false, 0.01, "uv", false);
        assert_eq!((r.islands, r.notes.clone()), (1, vec!["closed".to_string()]), "JS uwCubeConf islands/notes");
        check_uv(
            &m,
            "uv",
            16.970563,
            15.333333,
            &[
                [0.0, 0.0],
                [0.707107, 0.0],
                [1.414214, 0.0],
                [0.707107, 0.0],
                [0.471405, 0.0],
                [0.707107, 0.0],
                [0.942809, 0.0],
                [0.707107, 0.0],
            ],
            "JS uwCubeConf",
        );
        let mut c = cube();
        seams_from_sharp(&mut c, 30.0);
        let r = unwrap(&mut c, None, "angle", false, 0.01, "uv", false);
        assert_eq!((r.islands, r.notes.clone()), (6, Vec::<String>::new()), "JS uwCubeAngleSeam");
        check_uv(
            &c,
            "uv",
            15.568427,
            24.0,
            &[[0.0, 0.0], [0.707107, -0.707107], [1.414214, 0.0], [0.707107, 0.707107], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            "JS uwCubeAngleSeam",
        );
        let mut c2 = cube();
        seams_from_sharp(&mut c2, 30.0);
        let r = unwrap(&mut c2, None, "conformal", true, 0.01, "uv", false);
        assert_eq!((r.islands, r.notes.clone()), (6, Vec::<String>::new()), "JS uwCubeConfPack");
        check_uv(
            &c2,
            "uv",
            24.440001,
            12.311576,
            &[
                [0.008522, 0.008522],
                [0.324811, 0.008522],
                [0.324811, 0.324811],
                [0.008522, 0.324811],
                [0.341856, 0.008522],
                [0.658144, 0.008522],
                [0.658144, 0.324811],
                [0.341856, 0.324811],
            ],
            "JS uwCubeConfPack",
        );
        for (method, what) in [("angle", "JS uwGridAngle"), ("conformal", "JS uwGridConf")] {
            let mut g = grid(2.0, 2.0);
            let r = unwrap(&mut g, None, method, false, 0.01, "uv", false);
            assert_eq!((r.islands, r.notes.clone()), (1, Vec::<String>::new()), "{what} islands/notes");
            check_uv(
                &g,
                "uv",
                18.96,
                12.0,
                &[[0.0, 0.0], [0.5, 0.0], [0.5, 0.5], [0.0, 0.5], [0.5, 0.0], [1.0, 0.0], [1.0, 0.5], [0.5, 0.5]],
                what,
            );
        }
        let mut g = grid(2.0, 2.0);
        let gh = g.outgoing_ro(4).into_iter().find(|&x| g.half_edge_twin(x) >= 0).unwrap();
        mark_seams(&mut g, &[gh], true);
        let r = unwrap(&mut g, None, "angle", false, 0.01, "uv", false);
        assert_eq!((r.islands, seam_flags(&g)), (1, 2), "JS uwGridSeam islands/seams");
        check_uv(
            &g,
            "uv",
            18.96,
            12.0,
            &[[0.0, 0.0], [0.5, 0.0], [0.5, 0.5], [0.0, 0.5], [0.5, 0.0], [1.0, 0.0], [1.0, 0.5], [0.5, 0.5]],
            "JS uwGridSeam",
        );
        let mut g4 = grid(2.0, 2.0);
        let gh4 = g4.outgoing_ro(4).into_iter().find(|&x| g4.half_edge_twin(x) >= 0).unwrap();
        mark_seams(&mut g4, &[gh4], true);
        unwrap(&mut g4, None, "angle", true, 0.02, "uv", false);
        check_uv(
            &g4,
            "uv",
            18.96,
            11.66994,
            &[
                [0.021073, 0.021073],
                [0.5, 0.021073],
                [0.5, 0.5],
                [0.021073, 0.5],
                [0.5, 0.021073],
                [0.978927, 0.021073],
                [0.978927, 0.5],
                [0.5, 0.5],
            ],
            "JS uwGridSeamPack",
        );
        let mut cy = cyl();
        seams_from_sharp(&mut cy, 30.0);
        let r = unwrap(&mut cy, None, "angle", false, 0.01, "uv", false);
        assert_eq!((r.islands, seam_flags(&cy)), (8, 36), "JS uwCylAngle islands/seams");
        check_uv(
            &cy,
            "uv",
            19.416408,
            21.0,
            &[
                [0.75, 0.433013],
                [0.25, 0.433013],
                [0.0, 0.0],
                [0.25, -0.433013],
                [0.75, -0.433013],
                [1.0, 0.0],
                [1.0, 0.0],
                [0.75, 0.433013],
            ],
            "JS uwCylAngle",
        );
        let mut cy2 = cyl();
        seams_from_sharp(&mut cy2, 30.0);
        unwrap(&mut cy2, None, "angle", true, 0.01, "uv.1", false);
        check_uv(
            &cy2,
            "uv.1",
            40.002183,
            21.331344,
            &[
                [0.10711, 0.347984],
                [0.009356, 0.17867],
                [0.10711, 0.009356],
                [0.302617, 0.009356],
                [0.40037, 0.17867],
                [0.302617, 0.347984],
                [0.712343, 0.347984],
                [0.516837, 0.347984],
            ],
            "JS uwCylAnglePack",
        );
        let mut i = ico();
        seams_from_sharp(&mut i, 60.0);
        let r = unwrap(&mut i, None, "angle", false, 0.01, "uv", false);
        assert_eq!((r.islands, r.notes.clone()), (1, vec!["closed".to_string()]), "JS uwIcoAngle islands/notes");
        check_uv(
            &i,
            "uv",
            240.000001,
            264.942908,
            &[
                [0.810481, 0.0],
                [0.630997, 0.0],
                [0.895205, 0.0],
                [0.578991, 0.0],
                [0.816481, 0.0],
                [0.630997, 0.0],
                [1.0, 0.0],
                [0.895205, 0.0],
            ],
            "JS uwIcoAngle",
        );
        let mut i2 = ico();
        seams_from_sharp(&mut i2, 60.0);
        unwrap(&mut i2, None, "angle", true, 0.01, "uv", false);
        check_uv(
            &i2,
            "uv",
            119.999998,
            66.235724,
            &[
                [0.59476, 0.0],
                [0.684502, 0.0],
                [0.552398, 0.0],
                [0.710504, 0.0],
                [0.59176, 0.0],
                [0.684502, 0.0],
                [0.5, 0.0],
                [0.552398, 0.0],
            ],
            "JS uwIcoPack",
        );
        let mut gs = grid(2.0, 2.0);
        let r = unwrap(&mut gs, Some(&[0, 1]), "conformal", false, 0.01, "uv", false);
        assert_eq!((r.islands, r.notes.clone()), (1, Vec::<String>::new()), "JS uwGridSub");
        check_uv(
            &gs,
            "uv",
            18.96,
            12.0,
            &[[0.0, 0.0], [0.5, 0.0], [0.5, 0.5], [0.0, 0.5], [0.5, 0.0], [1.0, 0.0], [1.0, 0.5], [0.5, 0.5]],
            "JS uwGridSub",
        );
    }
    // ---- projections ----
    {
        let mut m = cube();
        assert_eq!(project_box(&mut m, None, Some(1.0), "uv"), 6, "JS projBoxCube n");
        check_uv(
            &m,
            "uv",
            28.44,
            24.0,
            &[[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            "JS projBoxCube",
        );
        let mut m = grid(2.0, 2.0);
        assert_eq!(project_box(&mut m, None, None, "uv"), 4, "JS projBoxGrid n");
        check_uv(
            &m,
            "uv",
            18.96,
            12.0,
            &[[0.0, 0.0], [0.5, 0.0], [0.5, 0.5], [0.0, 0.5], [0.5, 0.0], [1.0, 0.0], [1.0, 0.5], [0.5, 0.5]],
            "JS projBoxGrid",
        );
        let mut m = grid(2.0, 2.0);
        assert_eq!(project_box(&mut m, Some(&[0, 2]), Some(2.0), "uv"), 2, "JS projBoxSub n");
        check_uv(
            &m,
            "uv",
            15.22,
            9.0,
            &[[0.0, 0.0], [0.25, 0.0], [0.25, 0.25], [0.0, 0.25], [0.5, 0.0], [1.0, 0.0], [1.0, 0.5], [0.5, 0.5]],
            "JS projBoxSub",
        );
        let mut m = cyl();
        assert_eq!(project_cylinder(&mut m, None, "z", "uv"), 8, "JS projCyl n");
        check_uv(
            &m,
            "uv",
            47.66,
            37.166667,
            &[[0.833333, 0.0], [0.666667, 0.0], [0.5, 0.0], [1.333333, 0.0], [1.166667, 0.0], [1.0, 0.0], [1.0, 1.0], [1.166667, 1.0]],
            "JS projCyl",
        );
        let mut m = ico();
        assert_eq!(project_sphere(&mut m, None, "z", "uv"), 80, "JS projSph n");
        check_uv(
            &m,
            "uv",
            293.400003,
            165.286857,
            &[
                [0.338104, 0.5],
                [0.411896, 0.6],
                [0.30807, 0.666667],
                [0.5, 0.676208],
                [0.411896, 0.8],
                [0.411896, 0.6],
                [0.25, 0.823792],
                [0.30807, 0.666667],
            ],
            "JS projSph",
        );
        let mut m = cube();
        let screen = |p: [f64; 3]| -> Option<[f64; 2]> { Some([p[0] * 10.0 + 5.0, p[1] * -10.0 + 5.0]) };
        assert_eq!(project_view(&mut m, None, &screen, "uv"), 6, "JS projView n");
        check_uv(
            &m,
            "uv",
            28.44,
            24.0,
            &[[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            "JS projView",
        );
        let mut m = cube();
        assert_eq!(project_cylinder(&mut m, None, "x", "uv.1"), 6, "JS projCylX n");
        check_uv(
            &m,
            "uv.1",
            34.44,
            28.375,
            &[[0.625, 0.0], [0.875, 0.0], [0.875, 1.0], [0.625, 1.0], [0.375, 0.0], [0.375, 1.0], [0.125, 1.0], [0.125, 0.0]],
            "JS projCylX",
        );
    }
    // ---- bestAngle, uvIslands, pack ----
    {
        let want = [0.0, 0.785398, 0.0];
        let cases: [&[[f64; 2]]; 3] = [
            &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            &[[0.0, 0.0], [2.0, 1.0], [1.0, 2.0], [-0.5, 0.5]],
            &[[0.0, 0.0], [1.0, 0.0], [0.5, 0.8], [0.1, 0.3], [0.8, 0.2]],
        ];
        for (i, c) in cases.iter().enumerate() {
            let a = best_angle(c);
            assert!(near(a, want[i]), "JS bestAngle #{i}: {a} vs {}", want[i]);
        }
        let mut m = grid(2.0, 2.0);
        project_box(&mut m, None, None, "uv");
        assert_eq!(uv_islands(&m, None, "uv", false), vec![vec![0, 1, 2, 3]], "JS uvIslGrid");
        let mut g = grid(2.0, 2.0);
        let gh = g.outgoing_ro(4).into_iter().find(|&x| g.half_edge_twin(x) >= 0).unwrap();
        mark_seams(&mut g, &[gh], true);
        project_box(&mut g, None, None, "uv");
        assert_eq!(uv_islands(&g, None, "uv", false), vec![vec![0, 1, 2, 3]], "JS uvIslSeam");
        // pack with margins
        let mut pm = cube();
        seams_from_sharp(&mut pm, 30.0);
        unwrap(&mut pm, None, "angle", false, 0.01, "uv", false);
        let r = pack(&mut pm, None, 0.01, true, "uv", None, None);
        assert_eq!((r.islands, r.failed), (6, false), "JS packCube islands");
        assert!(near(r.side, 3.16166632302369), "JS packCube side {}", r.side);
        check_uv(
            &pm,
            "uv",
            24.440001,
            12.311576,
            &[
                [0.341856, 0.008522],
                [0.658144, 0.008522],
                [0.658144, 0.324811],
                [0.341856, 0.324811],
                [0.008522, 0.341856],
                [0.324811, 0.341856],
                [0.324811, 0.658144],
                [0.008522, 0.658144],
            ],
            "JS packCube",
        );
        let mut pm = cube();
        seams_from_sharp(&mut pm, 30.0);
        unwrap(&mut pm, None, "angle", false, 0.01, "uv", false);
        let r = pack(&mut pm, None, 0.01, false, "uv", None, None);
        assert!(near(r.side, 3.5888331489033582), "JS packCubeNoRot side {}", r.side);
        check_uv(
            &pm,
            "uv",
            25.157896,
            12.641622,
            &[
                [0.008109, 0.205139],
                [0.205139, 0.008109],
                [0.402169, 0.205139],
                [0.205139, 0.402169],
                [0.008109, 0.418388],
                [0.286751, 0.418388],
                [0.286751, 0.69703],
                [0.008109, 0.69703],
            ],
            "JS packCubeNoRot",
        );
        let mut pm = cube();
        seams_from_sharp(&mut pm, 30.0);
        unwrap(&mut pm, None, "angle", false, 0.01, "uv", false);
        let r = pack(&mut pm, None, 0.01, true, "uv", Some(0.02), None);
        assert_eq!((r.islands, r.failed), (6, false), "JS packCubeGap islands");
        assert!(near(r.side, 3.2608752363366564), "JS packCubeGap side {}", r.side);
        check_uv(
            &pm,
            "uv",
            23.069602,
            12.19644,
            &[
                [0.346667, 0.02],
                [0.653333, 0.02],
                [0.653333, 0.326667],
                [0.346667, 0.326667],
                [0.673333, 0.02],
                [0.98, 0.02],
                [0.98, 0.326667],
                [0.673333, 0.326667],
            ],
            "JS packCubeGap",
        );
        let mut pm = grid(2.0, 2.0);
        let gh = pm.outgoing_ro(4).into_iter().find(|&x| pm.half_edge_twin(x) >= 0).unwrap();
        mark_seams(&mut pm, &[gh], true);
        project_box(&mut pm, None, None, "uv");
        let r = pack(&mut pm, None, 0.01, true, "uv", Some(0.05), None);
        assert!(near(r.side, 1.1111120991408825), "JS packGridGap side {}", r.side);
        check_uv(
            &pm,
            "uv",
            18.96,
            11.239994,
            &[[0.05, 0.05], [0.5, 0.05], [0.5, 0.5], [0.05, 0.5], [0.5, 0.05], [0.95, 0.05], [0.95, 0.5], [0.5, 0.5]],
            "JS packGridGap",
        );
        let mut pm = cube();
        seams_from_sharp(&mut pm, 30.0);
        unwrap(&mut pm, None, "angle", false, 0.01, "uv", false);
        let r = pack(&mut pm, None, 0.01, true, "uv", Some(0.4), None);
        assert_eq!((r.islands, r.failed, r.side), (6, true, 0.0), "JS packFail");
        check_uv(
            &pm,
            "uv",
            15.568427,
            24.0,
            &[[0.0, 0.0], [0.707107, -0.707107], [1.414214, 0.0], [0.707107, 0.707107], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            "JS packFail unchanged",
        );
        let mut pm = grid(2.0, 2.0);
        project_box(&mut pm, None, None, "uv");
        let gr = [vec![0, 1], vec![2, 3]];
        let r = pack(&mut pm, None, 0.01, true, "uv", None, Some(&gr));
        assert_eq!(r.islands, 2, "JS packGroups islands");
        assert!(near(r.side, 1.044), "JS packGroups side {}", r.side);
    }
    // ---- stretch ----
    {
        let mut c = cyl();
        seams_from_sharp(&mut c, 30.0);
        unwrap(&mut c, None, "angle", true, 0.01, "uv", false);
        let st = stretch(&c, "angle", "uv");
        let sa = stretch(&c, "area", "uv");
        let sum32 = |a: &[f32]| a.iter().map(|x| *x as f64).sum::<f64>();
        assert!(near(sum32(&st), 1e-6), "JS stretch angle sum {}", sum32(&st));
        assert!(near(sum32(&sa), 1e-6), "JS stretch area sum {}", sum32(&sa));
        assert!(st.iter().take(8).all(|x| near(*x as f64, 0.0)), "JS stretch angle first");
        let p = grid(1.0, 1.0);
        let sp = stretch(&p, "angle", "uv");
        let not_one = sp.iter().filter(|x| **x != 1.0).count();
        assert_eq!(not_one, 1, "JS stretch noUv count");
        let mut nu = grid(1.0, 1.0);
        nu.remove_attr("uv");
        let sn = stretch(&nu, "angle", "uv");
        assert!(near(sn[0] as f64, 1.0), "JS stretchNoUv");
    }
    // ---- overlaps, check, second copy/remove ----
    {
        assert_eq!(
            [
                tris_overlap(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0], &[0.2, 0.2, 0.8, 0.2, 0.2, 0.8]),
                tris_overlap(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0], &[1.0, 0.0, 2.0, 0.0, 1.0, 1.0]),
                tris_overlap(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0], &[2.0, 2.0, 3.0, 2.0, 2.0, 3.0]),
                tris_overlap(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0], &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0]),
            ],
            [true, false, false, true],
            "JS trisOverlap"
        );
        let mut g = grid(2.0, 2.0);
        project_box(&mut g, None, None, "uv");
        assert!(overlaps(&g, "uv", None).is_empty(), "JS overlapsClean");
        let (c0, c1) = (g.face_corners(0), g.face_corners(1));
        let vals: Vec<[f64; 2]> = c0.iter().map(|h| g.uv(*h).unwrap()).collect();
        for i in 0..4 {
            let _ = g.set_attr("uv", c1[i], &[vals[i][0], vals[i][1]]);
        }
        assert_eq!(overlaps(&g, "uv", None), vec![[0, 1]], "JS overlapsMade");
        let absent = check_set(&g, SECOND);
        assert_eq!((absent.overlaps, absent.outside, absent.empty, absent.islands), (0, 0, 0, 0), "JS checkAbsent");
        assert_eq!(copy_first_to_second(&mut g), 16, "JS copy");
        let cs = check_set(&g, SECOND);
        assert_eq!((cs.overlaps, cs.outside, cs.empty, cs.islands), (1, 0, 0, 2), "JS checkSecond");
        assert!(near(cs.used, 1.0), "JS checkSecond used {}", cs.used);
        assert_eq!(overlaps(&g, SECOND, None), vec![[0, 1]], "JS overlapsSecond");
        assert_eq!([remove_second_set(&mut g), remove_second_set(&mut g), g.has_attr(SECOND)], [true, false, false], "JS removeSecond");
    }
    // ---- makeSecondSet ----
    {
        let mk = || -> Mesh {
            let mut c = cube();
            seams_from_sharp(&mut c, 30.0);
            unwrap(&mut c, None, "angle", true, 0.01, "uv", false);
            c
        };
        let mut m = mk();
        let r = make_second_set(&mut m, 256.0, 4.0, "first").unwrap();
        assert_eq!((r.islands, r.overlaps, r.from), (6, 0, "first"), "JS secondCube r");
        assert!(near(r.used, 0.585935551791209), "JS secondCube used {}", r.used);
        let c = check_set(&m, SECOND);
        assert_eq!((c.overlaps, c.outside, c.empty, c.islands), (0, 0, 0, 6), "JS secondCube check");
        assert!(near(c.used, 0.585935551791209), "JS secondCube check used");
        check_uv(
            &m,
            SECOND,
            24.502502,
            12.249019,
            &[
                [0.015625, 0.65625],
                [0.015625, 0.34375],
                [0.328125, 0.34375],
                [0.328125, 0.65625],
                [0.34375, 0.34375],
                [0.65625, 0.34375],
                [0.65625, 0.65625],
                [0.34375, 0.65625],
            ],
            "JS secondCube uv1",
        );
        check_uv(
            &m,
            "uv",
            24.440001,
            12.311576,
            &[
                [0.341856, 0.008522],
                [0.658144, 0.008522],
                [0.658144, 0.324811],
                [0.341856, 0.324811],
                [0.008522, 0.341856],
                [0.324811, 0.341856],
                [0.324811, 0.658144],
                [0.008522, 0.658144],
            ],
            "JS secondCube uv unchanged",
        );
        let mut m = mk();
        let r = make_second_set(&mut m, 256.0, 4.0, "unwrap").unwrap();
        assert_eq!((r.islands, r.overlaps, r.from), (6, 0, "unwrap"), "JS secondCubeUnwrap r");
        assert!(near(r.used, 0.5859355611044188), "JS secondCubeUnwrap used {}", r.used);
        check_uv(
            &m,
            SECOND,
            23.045628,
            12.249019,
            &[
                [0.34375, 0.015625],
                [0.65625, 0.015625],
                [0.65625, 0.328125],
                [0.34375, 0.328125],
                [0.671875, 0.015625],
                [0.984375, 0.015625],
                [0.984375, 0.328125],
                [0.671875, 0.328125],
            ],
            "JS secondCubeUnwrap uv1",
        );
        let mut g = grid(2.0, 2.0);
        let r = make_second_set(&mut g, 256.0, 4.0, "unwrap").unwrap();
        assert_eq!((r.islands, r.overlaps, r.from), (1, 0, "unwrap"), "JS secondGridUnwrap r");
        assert!(near(r.used, 0.9384749782045538), "JS secondGridUnwrap used {}", r.used);
        check_uv(
            &g,
            SECOND,
            18.96,
            11.7539,
            &[
                [0.015625, 0.015625],
                [0.5, 0.015625],
                [0.5, 0.5],
                [0.015625, 0.5],
                [0.5, 0.015625],
                [0.984375, 0.015625],
                [0.984375, 0.5],
                [0.5, 0.5],
            ],
            "JS secondGridUnwrap uv1",
        );
        check_uv(
            &g,
            "uv",
            18.96,
            12.0,
            &[[0.0, 0.0], [0.5, 0.0], [0.5, 0.5], [0.0, 0.5], [0.5, 0.0], [1.0, 0.0], [1.0, 0.5], [0.5, 0.5]],
            "JS secondGridUnwrap uv unchanged",
        );
        let mut m = mk();
        assert_eq!(make_second_set(&mut m, 8.0, 4.0, "first").err(), Some("uv_range"), "JS secondBadSize");
        let mut m = mk();
        assert_eq!(make_second_set(&mut m, 64.0, 10.0, "first").err(), Some("uv_range"), "JS secondBadMargin");
        let mut empty = Mesh::from_lists(&[[0.0, 0.0, 0.0]], &[]).unwrap();
        assert_eq!(make_second_set(&mut empty, 1024.0, 4.0, "first").err(), Some("uv_nofaces"), "JS secondNoFaces");
        let mut b = mk();
        let cs = b.face_corners(0);
        for h in cs {
            let _ = b.set_attr("uv", h, &[0.5, 0.5]);
        }
        let r = make_second_set(&mut b, 256.0, 4.0, "first").unwrap();
        assert_eq!((r.islands, r.overlaps, r.from), (6, 0, "first"), "JS secondFolded r");
        assert!(near(r.used, 0.585935551791209), "JS secondFolded used {}", r.used);
        check_uv(
            &b,
            SECOND,
            24.502502,
            12.249019,
            &[
                [0.34375, 0.015625],
                [0.65625, 0.015625],
                [0.65625, 0.328125],
                [0.34375, 0.328125],
                [0.34375, 0.34375],
                [0.65625, 0.34375],
                [0.65625, 0.65625],
                [0.34375, 0.65625],
            ],
            "JS secondFolded uv1",
        );
        check_uv(
            &b,
            "uv",
            26.266667,
            13.000387,
            &[
                [0.5, 0.5],
                [0.5, 0.5],
                [0.5, 0.5],
                [0.5, 0.5],
                [0.008522, 0.341856],
                [0.324811, 0.341856],
                [0.324811, 0.658144],
                [0.008522, 0.658144],
            ],
            "JS secondFolded uv",
        );
    }
}
