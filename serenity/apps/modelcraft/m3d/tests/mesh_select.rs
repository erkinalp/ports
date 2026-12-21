//! Oracle from node with app/mesh/select.js, app/mesh.js and app/mesh/primitives.js at modelcraft-v0.14.0.
use cc_m3d::mesh_primitives::{PrimOpts, make_primitive};
use cc_m3d::mesh_select::{Counts, MODES, MeshSelection};
use cc_m3d::mesh_ws::{FL_HIDE, Mesh};

fn cube() -> Mesh {
    make_primitive("cube", &PrimOpts { size: Some(1.0), ..Default::default() }).unwrap()
}
fn grid(x: f64, y: f64) -> Mesh {
    make_primitive("grid", &PrimOpts { size: Some(1.0), x: Some(x), y: Some(y), ..Default::default() }).unwrap()
}
fn ico() -> Mesh {
    make_primitive("icosphere", &PrimOpts { r: Some(1.0), subdiv: Some(1.0), ..Default::default() }).unwrap()
}
struct Snap {
    mode: String,
    counts: Counts,
    verts: Vec<i32>,
    edges: Vec<i32>,
    faces: Vec<i32>,
}
fn snap(s: &MeshSelection, m: &Mesh) -> Snap {
    Snap { mode: s.mode.clone(), counts: s.counts(m), verts: s.verts(m), edges: s.edges(m), faces: s.faces(m) }
}
fn check(s: &MeshSelection, m: &Mesh, mode: &str, counts: (usize, usize, usize), verts: &[i32], edges: &[i32], faces: &[i32], what: &str) {
    let x = snap(s, m);
    assert_eq!(x.mode, mode, "{what} mode");
    assert_eq!((x.counts.verts, x.counts.edges, x.counts.faces), counts, "{what} counts");
    assert_eq!(x.verts, verts, "{what} verts");
    assert_eq!(x.edges, edges, "{what} edges");
    assert_eq!(x.faces, faces, "{what} faces");
}

#[test]
fn select_oracle() {
    assert_eq!(MODES.to_vec(), vec!["vert", "edge", "face"]);
    let m = cube();
    let s0 = MeshSelection::new(&m, "vert");
    let s1 = MeshSelection::new(&m, "edge");
    let s2 = MeshSelection::new(&m, "face");
    let s3 = MeshSelection::new(&m, "nope");
    assert_eq!((s0.mode.as_str(), s1.mode.as_str(), s2.mode.as_str(), s3.mode.as_str()), ("vert", "edge", "face", "vert"), "JS ctor modes");
    assert_eq!((s0.v.len(), s0.e.len(), s0.f.len()), (8, 24, 6), "JS ctor array sizes");
    // pickFace 0 set: flush makes the verts, edges and face follow
    let mut f0 = MeshSelection::new(&m, "vert");
    f0.pick_face(&m, 0, "set");
    check(&f0, &m, "vert", (4, 4, 1), &[0, 1, 2, 3], &[0, 1, 2, 3], &[0], "JS pickFace0");
    // pickVert 0 set
    let mut pv = MeshSelection::new(&m, "vert");
    pv.pick_vert(&m, 0, "set");
    check(&pv, &m, "vert", (1, 0, 0), &[0], &[], &[], "JS pickVert0");
    // pickVert 0 set, add 3, toggle 1, remove 0
    let mut pv2 = MeshSelection::new(&m, "vert");
    pv2.pick_vert(&m, 0, "set");
    pv2.pick_vert(&m, 3, "add");
    pv2.pick_vert(&m, 1, "toggle");
    pv2.pick_vert(&m, 0, "remove");
    check(&pv2, &m, "vert", (2, 0, 0), &[1, 3], &[], &[], "JS pickVertOps");
    // pickEdge syncs its twin; remove and toggle
    let e_h = m.outgoing_ro(0).into_iter().find(|&x| m.head(x) == 1).unwrap();
    assert_eq!((e_h, m.half_edge_twin(e_h)), (8, 3), "JS pickEdge h/t");
    let mut pe = MeshSelection::new(&m, "vert");
    pe.pick_edge(&m, e_h, "set");
    check(&pe, &m, "vert", (2, 1, 0), &[0, 1], &[3], &[], "JS pickEdge");
    pe.pick_edge(&m, e_h, "remove");
    check(&pe, &m, "vert", (0, 0, 0), &[], &[], &[], "JS pickEdgeRemoved");
    assert!(pe.empty(), "JS pickEdgeRemoved empty");
    pe.pick_edge(&m, e_h, "toggle");
    check(&pe, &m, "vert", (2, 1, 0), &[0, 1], &[3], &[], "JS pickEdgeToggled");

    // all() / invert per mode
    let all_edges = [0, 1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 17];
    for mode in ["vert", "edge", "face"] {
        let mut a = MeshSelection::new(&m, mode);
        a.all(&m);
        check(&a, &m, mode, (8, 12, 6), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 1, 2, 3, 4, 5], &format!("JS all_{mode}"));
        a.invert(&m);
        check(&a, &m, mode, (0, 0, 0), &[], &[], &[], &format!("JS allInv_{mode}"));
        let mut b = MeshSelection::new(&m, mode);
        b.invert(&m);
        check(&b, &m, mode, (8, 12, 6), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 1, 2, 3, 4, 5], &format!("JS inv0_{mode}"));
    }
    // a hidden face stays out of all() and invert()
    let mut mh = cube();
    mh.set_face_flag(0, FL_HIDE, true);
    for mode in ["vert", "edge", "face"] {
        let mut a = MeshSelection::new(&mh, mode);
        a.all(&mh);
        check(&a, &mh, mode, (8, 12, 5), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[1, 2, 3, 4, 5], &format!("JS hau_{mode}"));
        a.invert(&mh);
        check(&a, &mh, mode, (0, 0, 0), &[], &[], &[], &format!("JS hauInv_{mode}"));
    }
    // setMode chain
    let mut sm = MeshSelection::new(&m, "vert");
    sm.pick_face(&m, 0, "set");
    check(&sm, &m, "vert", (4, 4, 1), &[0, 1, 2, 3], &[0, 1, 2, 3], &[0], "JS sm0");
    sm.set_mode(&m, "vert");
    check(&sm, &m, "vert", (4, 4, 1), &[0, 1, 2, 3], &[0, 1, 2, 3], &[0], "JS sm1");
    sm.set_mode(&m, "edge");
    check(&sm, &m, "edge", (4, 4, 1), &[0, 1, 2, 3], &[0, 1, 2, 3], &[0], "JS sm2");
    sm.set_mode(&m, "face");
    check(&sm, &m, "face", (4, 4, 1), &[0, 1, 2, 3], &[0, 1, 2, 3], &[0], "JS sm3");

    // grow / shrink (vert and face)
    let mut g = MeshSelection::new(&m, "vert");
    g.pick_vert(&m, 0, "set");
    check(&g, &m, "vert", (1, 0, 0), &[0], &[], &[], "JS growV0");
    g.grow(&m);
    check(&g, &m, "vert", (7, 9, 3), &[0, 1, 2, 3, 4, 5, 7], &[0, 1, 2, 3, 4, 7, 9, 11, 17], &[0, 2, 5], "JS growV1");
    g.grow(&m);
    check(&g, &m, "vert", (8, 12, 6), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 1, 2, 3, 4, 5], "JS growV2");
    g.shrink(&m);
    check(&g, &m, "vert", (8, 12, 6), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 1, 2, 3, 4, 5], "JS shrinkV1");
    let mut gf = MeshSelection::new(&m, "face");
    gf.pick_face(&m, 0, "set");
    check(&gf, &m, "face", (4, 4, 1), &[0, 1, 2, 3], &[0, 1, 2, 3], &[0], "JS gf0");
    gf.grow(&m);
    check(&gf, &m, "face", (8, 12, 5), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 2, 3, 4, 5], "JS gf1");
    gf.grow(&m);
    check(&gf, &m, "face", (8, 12, 6), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 1, 2, 3, 4, 5], "JS gf2");
    gf.shrink(&m);
    check(&gf, &m, "face", (8, 12, 6), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 1, 2, 3, 4, 5], "JS gfs1");

    // linked / linkedFrom
    let mut two = MeshSelection::new(&m, "vert");
    two.pick_vert(&m, 0, "set");
    two.linked(&m);
    check(&two, &m, "vert", (8, 12, 6), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 1, 2, 3, 4, 5], "JS linkedV");
    let mut lf = MeshSelection::new(&m, "face");
    lf.linked_from(&m, 0, "face", "set", |_| false);
    check(&lf, &m, "face", (8, 12, 6), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 1, 2, 3, 4, 5], "JS linkedFrom0");
    lf.linked_from(&m, 0, "face", "add", |_| false);
    check(&lf, &m, "face", (8, 12, 6), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 1, 2, 3, 4, 5], "JS linkedFromAdd");

    // edge loops, rings and face loops on the cube
    let mut l = MeshSelection::new(&m, "vert");
    assert_eq!(l.loop_edges(&m, e_h), vec![3], "JS loopEdges");
    assert_eq!(l.ring_edges(&m, e_h), vec![3, 4, 6, 1], "JS ringEdges");
    l.loop_edge(&m, e_h, "set");
    check(&l, &m, "vert", (2, 1, 0), &[0, 1], &[3], &[], "JS loopSel");
    l.ring_edge(&m, e_h, "add");
    check(&l, &m, "vert", (8, 4, 0), &[0, 1, 2, 3, 4, 5, 6, 7], &[1, 3, 4, 6], &[], "JS ringSel");
    l.face_loop(&m, e_h, "set");
    check(&l, &m, "vert", (8, 12, 4), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 1, 2, 4], "JS faceLoopSel");
    assert_eq!(l.next_loop(&m, e_h), -1, "JS nextLoop");
    assert_eq!(l.next_loop(&m, m.half_edge_twin(e_h)), -1, "JS nextLoop twin");

    // border loop and nextBorder on a 2x2 grid
    let gm = grid(2.0, 2.0);
    let gl = MeshSelection::new(&gm, "vert");
    let bh = gm.outgoing_ro(0).into_iter().find(|&x| gm.half_edge_twin(x) < 0).unwrap();
    assert_eq!(bh, 0, "JS gridBorder h");
    assert_eq!(gl.loop_edges(&gm, bh), vec![0, 4, 5, 13, 14, 10, 11, 3], "JS gridBorder loop");
    assert_eq!(gl.next_border(&gm, bh), 4, "JS gridBorder next");
    assert_eq!(gl.next_border(&gm, 4), 5, "JS gridBorder next2");
    let inner = gm.outgoing_ro(4).into_iter().find(|&x| gm.half_edge_twin(x) >= 0).unwrap();
    assert_eq!(inner, 9, "JS gridRing h");
    assert_eq!(gl.ring_edges(&gm, inner), vec![9, 11, 13], "JS gridRing ring");
    assert_eq!(gl.loop_edges(&gm, inner), vec![9, 1], "JS gridRing loop");
    let g3 = grid(3.0, 3.0);
    let gl3 = MeshSelection::new(&g3, "vert");
    let h3 = g3.outgoing_ro(4).into_iter().find(|&x| g3.half_edge_twin(x) >= 0).unwrap();
    assert_eq!(h3, 12, "JS grid3Loop h");
    assert_eq!(gl3.loop_edges(&g3, h3), vec![2, 6, 10], "JS grid3Loop loop");

    // byAngle and sharp
    let ico_m = ico();
    let mut ang = MeshSelection::new(&ico_m, "face");
    ang.pick_face(&ico_m, 0, "set");
    ang.by_angle(&ico_m, 10.0);
    check(&ang, &ico_m, "face", (3, 3, 1), &[0, 12, 14], &[0, 1, 2], &[0], "JS byAngle10");
    let mut ang30 = MeshSelection::new(&ico_m, "face");
    ang30.pick_face(&ico_m, 0, "set");
    ang30.by_angle(&ico_m, 30.0);
    assert_eq!(ang30.counts(&ico_m), Counts { verts: 42, edges: 120, faces: 80 }, "JS byAngle30 all");
    let mut ang60 = MeshSelection::new(&ico_m, "face");
    ang60.pick_face(&ico_m, 0, "set");
    ang60.by_angle(&ico_m, 60.0);
    assert_eq!(ang60.counts(&ico_m), Counts { verts: 42, edges: 120, faces: 80 }, "JS byAngle60 all");
    let mut angc = MeshSelection::new(&m, "face");
    angc.pick_face(&m, 0, "set");
    angc.by_angle(&m, 50.0);
    check(&angc, &m, "face", (4, 4, 1), &[0, 1, 2, 3], &[0, 1, 2, 3], &[0], "JS byAngleCube");
    let mut sh = MeshSelection::new(&m, "vert");
    sh.sharp(&m, 30.0);
    check(&sh, &m, "vert", (8, 12, 6), &[0, 1, 2, 3, 4, 5, 6, 7], &all_edges, &[0, 1, 2, 3, 4, 5], "JS sharp30");
    let mut sh2 = MeshSelection::new(&m, "vert");
    sh2.sharp(&m, 120.0);
    check(&sh2, &m, "vert", (0, 0, 0), &[], &[], &[], "JS sharp120");
    let mut shi = MeshSelection::new(&ico_m, "vert");
    shi.sharp(&ico_m, 30.0);
    check(&shi, &ico_m, "vert", (0, 0, 0), &[], &[], &[], "JS sharpIco30");
    let mut shi10 = MeshSelection::new(&ico_m, "vert");
    shi10.sharp(&ico_m, 10.0);
    assert_eq!(shi10.counts(&ico_m), Counts { verts: 42, edges: 120, faces: 80 }, "JS sharpIco10 all");
    assert!(MeshSelection::new(&m, "vert").empty(), "JS empty0");
}
