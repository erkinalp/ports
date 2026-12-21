//! Oracle from node with app/mesh/pick.js, app/mesh/paint-select.js, app/mesh/lasso-select.js, app/mesh/select.js,
//! app/camera.js and app/mesh/primitives.js at modelcraft-v0.14.0: MeshPicker (hit, at, inRect, seen), brushPick,
//! strokePick, lassoPick and applyPick over the real camera.
use cc_m3d::mesh_lasso::lasso_pick;
use cc_m3d::mesh_paint_select::{apply_pick, brush_pick, stroke_pick};
use cc_m3d::mesh_pick::{MeshPicker, Rect, ViewCamera};
use cc_m3d::mesh_primitives::{PrimOpts, make_primitive};
use cc_m3d::mesh_select::MeshSelection;
use cc_m3d::mesh_ws::Mesh;
use cc_m3d::vec::{M4, apply, ident};
use cc_m3d_tools::camera::Camera;

fn cube() -> Mesh {
    make_primitive("cube", &PrimOpts { size: Some(1.0), ..Default::default() }).unwrap()
}
fn cam() -> Camera {
    let mut c = Camera::new();
    c.set_size(800.0, 600.0);
    c.clip(5.0);
    c
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-5 * (1.0 + b.abs())
}
fn pn(got: [f64; 3], want: [f64; 3], what: &str) {
    assert!(near(got[0], want[0]) && near(got[1], want[1]) && near(got[2], want[2]), "{what}: got {got:?}, want {want:?}");
}

#[test]
fn picker_oracle() {
    let cam = cam();
    let vp = cam.view_proj();
    let want_vp = [
        1.902957, -0.804733, -0.544108, -0.54371, 1.427218, 1.072977, 0.725478, 0.724947, 0.0, 2.874046, -0.423195, -0.422885, 0.0,
        -2.874046, 16.88823, 16.975831,
    ];
    for (i, w) in want_vp.iter().enumerate() {
        assert!(near(vp[i], *w), "JS camera vp[{i}]: {} vs {w}", vp[i]);
    }
    let pr = cam.project([0.5, 0.5, 1.0]).unwrap();
    assert!(near(pr[0], 440.017566) && near(pr[1], 297.58245) && near(pr[2], 0.994722), "JS camera project {pr:?}");
    let r = ViewCamera::ray(&cam, 400.0, 300.0);
    pn(r.d, [-0.54371, 0.724947, -0.422885], "JS camera ray d");
    pn(r.o, [9.0, -12.0, 8.0], "JS camera ray o");

    let m = cube();
    let mut pk = MeshPicker::new(&m, &ident());
    let proj: [[f64; 3]; 8] = [
        [360.555136, 353.446195, 0.994808],
        [405.822466, 369.997859, 0.994611],
        [439.02598, 348.163333, 0.994871],
        [394.596991, 332.967178, 0.995052],
        [359.541874, 302.444165, 0.994656],
        [405.977143, 317.693527, 0.994448],
        [440.017566, 297.58245, 0.994722],
        [394.464052, 283.612498, 0.994912],
    ];
    for v in 0..8 {
        pn(cam.project(pk.world(&m, v as i32)).unwrap(), proj[v], "JS projVerts");
    }
    let h = pk.hit(&m, &r).unwrap();
    assert_eq!(h.f, 1, "JS hit face");
    pn(h.p, [0.0, 0.0, 1.0], "JS hit p");
    assert!(near(h.t, 16.552945), "JS hit t {}", h.t);
    assert!(pk.fresh(&m), "JS fresh");
    pn(pk.world(&m, 0), [-0.5, -0.5, 0.0], "JS world v0");
    pn(pk.world(&m, 6), [0.5, 0.5, 1.0], "JS world v6");

    let s0 = cam.project(pk.world(&m, 0)).unwrap();
    let p = pk.at(&m, &cam, s0[0], s0[1], "vert", 10.0).unwrap();
    assert_eq!((p.kind, p.el), ("vert", 0), "JS atVert vert");
    pn(p.p, [-0.5, -0.5, 0.0], "JS atVert p");
    assert!(near(p.dist, 0.0));
    let p = pk.at(&m, &cam, s0[0], s0[1], "edge", 10.0).unwrap();
    assert_eq!((p.kind, p.el), ("edge", 0), "JS atVert edge");
    pn(p.p, [-0.5, 0.0, 0.0], "JS atVert edge p");
    let p = pk.at(&m, &cam, s0[0], s0[1], "face", 10.0).unwrap();
    assert_eq!((p.kind, p.el), ("face", 5), "JS atVert face");
    pn(p.p, [-0.5, -0.5, 0.0], "JS atVert face p");
    let p = pk.at(&m, &cam, s0[0], s0[1], "vert", 0.5).unwrap();
    assert_eq!((p.kind, p.el), ("vert", 0), "JS atTiny");
    assert!(near(p.dist, 0.0));
    let fc = cam.project([0.0, 0.0, 0.0]).unwrap();
    let p = pk.at(&m, &cam, fc[0], fc[1], "face", 10.0).unwrap();
    assert_eq!((p.kind, p.el), ("face", 2), "JS atFaceCenter face");
    assert!(near(p.dist, 0.0));
    assert!(pk.at(&m, &cam, fc[0], fc[1], "vert", 5.0).is_none(), "JS atFaceCenter vert null");
    assert!(pk.at(&m, &cam, fc[0], fc[1], "edge", 5.0).is_none(), "JS atFaceCenter edge null");
    for mode in ["vert", "face", "edge"] {
        assert!(pk.at(&m, &cam, 5.0, 5.0, mode, 10.0).is_none(), "JS atMiss {mode}");
    }
    let rect = Rect { x0: 0.0, y0: 0.0, x1: 799.0, y1: 599.0 };
    assert_eq!(pk.in_rect(&m, &cam, rect, "vert", false), vec![0, 1, 2, 3, 4, 5, 6, 7], "JS rect_vert_false");
    assert_eq!(pk.in_rect(&m, &cam, rect, "vert", true), vec![0, 1, 2, 4, 5, 6, 7], "JS rect_vert_true");
    assert_eq!(pk.in_rect(&m, &cam, rect, "edge", false), vec![0, 1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 17], "JS rect_edge_false");
    assert_eq!(pk.in_rect(&m, &cam, rect, "edge", true), vec![2, 3, 4, 5, 6, 7, 9, 11, 13], "JS rect_edge_true");
    assert_eq!(pk.in_rect(&m, &cam, rect, "face", false), vec![0, 1, 2, 3, 4, 5], "JS rect_face_false");
    assert_eq!(pk.in_rect(&m, &cam, rect, "face", true), vec![1, 2, 3], "JS rect_face_true");
    let small = Rect { x0: s0[0] - 40.0, y0: s0[1] - 40.0, x1: s0[0] + 40.0, y1: s0[1] + 40.0 };
    assert_eq!(pk.in_rect(&m, &cam, small, "vert", false), vec![0, 3], "JS rectSmall");
    let seen: [bool; 6] = [true, true, false, true, true, true];
    let pts = [[-0.5, -0.5, 0.0], [0.5, 0.5, 1.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [10.0, 10.0, 10.0]];
    for (i, p) in pts.iter().enumerate() {
        assert_eq!(pk.seen(&m, &cam, *p), seen[i], "JS seen #{i}");
    }

    // a translated placement
    let mv: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.5, -0.25, 0.1, 1.0];
    let mut pk2 = MeshPicker::new(&m, &mv);
    let c = cam.project([0.5, -0.25, 0.6]).unwrap();
    assert!(near(c[0], 414.621027) && near(c[1], 333.564965) && near(c[2], 0.994584), "JS moved c {c:?}");
    let h = pk2.hit(&m, &r).unwrap();
    assert_eq!(h.f, 1, "JS moved hit face");
    pn(h.p, [0.128571, -0.171429, 1.1], "JS moved hit p");
    assert!(near(h.t, 16.316475), "JS moved hit t");
    pn(pk2.world(&m, 0), [0.0, -0.75, 0.1], "JS moved world0");
    let s6 = cam.project(pk2.world(&m, 6)).unwrap();
    let p = pk2.at(&m, &cam, s6[0], s6[1], "vert", 10.0).unwrap();
    assert_eq!((p.kind, p.el), ("vert", 6), "JS moved at vert");
    pn(p.p, [1.0, 0.25, 1.1], "JS moved at p");
    assert!(near(p.dist, 0.0));

    // brush select
    assert_eq!(brush_pick(&mut pk, &m, &cam, (400.0, 300.0, 250.0), "face", true), vec![1, 2, 3], "JS brushFace facing");
    assert_eq!(brush_pick(&mut pk, &m, &cam, (400.0, 300.0, 250.0), "face", false), vec![0, 1, 2, 3, 4, 5], "JS brushFace noFacing");
    assert_eq!(brush_pick(&mut pk, &m, &cam, (400.0, 300.0, 250.0), "vert", true), vec![0, 1, 2, 4, 5, 6, 7], "JS brushVert facing");
    assert_eq!(brush_pick(&mut pk, &m, &cam, (400.0, 300.0, 250.0), "vert", false), vec![0, 1, 2, 3, 4, 5, 6, 7], "JS brushVert noFacing");
    assert_eq!(
        brush_pick(&mut pk, &m, &cam, (400.0, 300.0, 250.0), "edge", true),
        vec![2, 3, 4, 5, 6, 7, 9, 11, 13],
        "JS brushEdge facing"
    );
    assert_eq!(
        brush_pick(&mut pk, &m, &cam, (400.0, 300.0, 250.0), "edge", false),
        vec![0, 1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 17],
        "JS brushEdge noFacing"
    );
    assert_eq!(brush_pick(&mut pk, &m, &cam, (400.0, 300.0, 20.0), "face", true), vec![1], "JS brushSmall");
    assert_eq!(stroke_pick(&mut pk, &m, &cam, [300.0, 300.0], [500.0, 400.0], 60.0, "face", true), vec![1, 2, 3], "JS stroke face");
    assert_eq!(
        stroke_pick(&mut pk, &m, &cam, [300.0, 300.0], [500.0, 400.0], 60.0, "vert", true),
        vec![0, 4, 5, 1, 7, 2],
        "JS stroke vert"
    );
    assert_eq!(
        stroke_pick(&mut pk, &m, &cam, [400.0, 300.0], [401.0, 300.0], 60.0, "face", false),
        vec![0, 1, 2, 3, 4, 5],
        "JS stroke short"
    );
    // lasso select
    let lp = [[100.0, 100.0], [700.0, 100.0], [700.0, 500.0], [100.0, 500.0]];
    assert_eq!(lasso_pick(&mut pk, &m, &cam, &lp, "face", true), vec![1, 2, 3], "JS lasso face");
    assert_eq!(lasso_pick(&mut pk, &m, &cam, &lp, "face", false), vec![0, 1, 2, 3, 4, 5], "JS lasso faceNo");
    assert_eq!(lasso_pick(&mut pk, &m, &cam, &lp, "vert", true), vec![0, 1, 2, 4, 5, 6, 7], "JS lasso vert");
    assert_eq!(lasso_pick(&mut pk, &m, &cam, &lp, "vert", false), vec![0, 1, 2, 3, 4, 5, 6, 7], "JS lasso vertNo");
    assert_eq!(lasso_pick(&mut pk, &m, &cam, &lp, "edge", true), vec![2, 3, 4, 5, 6, 7, 9, 11, 13], "JS lasso edge");
    assert!(lasso_pick(&mut pk, &m, &cam, &[[400.0, 300.0], [402.0, 300.0]], "face", true).is_empty(), "JS lasso tiny");
    // applyPick into a face-mode selection
    let mut sel = MeshSelection::new(&m, "face");
    apply_pick(&mut sel, &m, &[1, 3], "set");
    let co = sel.counts(&m);
    assert_eq!((co.verts, co.edges, co.faces), (6, 7, 2), "JS applySet counts");
    assert_eq!(sel.faces(&m), vec![1, 3], "JS applySet faces");
    assert_eq!(sel.verts(&m), vec![1, 2, 4, 5, 6, 7], "JS applySet verts");
    assert_eq!(sel.edges(&m), vec![2, 4, 5, 6, 7, 9, 13], "JS applySet edges");
    apply_pick(&mut sel, &m, &[1], "remove");
    let co = sel.counts(&m);
    assert_eq!((co.verts, co.edges, co.faces), (4, 4, 1), "JS applyRemove counts");
    assert_eq!(sel.faces(&m), vec![3], "JS applyRemove faces");
    apply_pick(&mut sel, &m, &[2, 4], "add");
    let co = sel.counts(&m);
    assert_eq!((co.verts, co.edges, co.faces), (8, 10, 3), "JS applyAdd counts");
    assert_eq!(sel.faces(&m), vec![2, 3, 4], "JS applyAdd faces");
    let _: &dyn ViewCamera = &cam;
    let _: &M4 = &vp;
    let _ = apply(&ident(), [0.0, 0.0, 0.0]);
}
