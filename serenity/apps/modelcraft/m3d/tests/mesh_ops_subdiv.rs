//! Oracle from node with app/mesh/ops.js at modelcraft-v0.14.0: subdivide (ops), loopCut/ringFrom, bridgeLoops.
use cc_m3d::mesh_ops::{bridge_loops, loop_cut, ring_from, subdivide};
use cc_m3d::mesh_ws::Mesh;

fn cube() -> (Mesh, Vec<i32>) {
    let mut m = Mesh::new();
    let pts = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 1.0],
        [1.0, 1.0, 1.0],
        [0.0, 1.0, 1.0],
    ];
    let ids: Vec<i32> = pts.iter().map(|p| m.add_vertex(p[0], p[1], p[2])).collect();
    for f in [[0usize, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]] {
        m.add_face(&f.iter().map(|&i| ids[i]).collect::<Vec<_>>(), -1).unwrap();
    }
    (m, ids)
}

#[test]
fn subdiv_loop_bridge_oracle() {
    let (mut m, _ids) = cube();
    let r = subdivide(&mut m, &[], &[0], 1).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), r.faces.len(), r.touched.len()), (5, 4, 8), "JS subdivide 5/4/8");
    assert_eq!((inf.verts, inf.faces, inf.tris), (13, 9, 22), "JS subdivide info 13/9/22");
    assert!((inf.area - 6.0).abs() < 1e-9 && (inf.volume.unwrap_or(0.0) - 1.0).abs() < 1e-9);
    let (mut m, ids) = cube();
    let h = m.find_he(ids[0], ids[1]);
    let ring = ring_from(&m, h);
    assert_eq!((ring.edges.len(), ring.faces.len()), (4, 4), "JS ring 4 edges 4 faces");
    let r = loop_cut(&mut m, h, 1, 0.0).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), r.edges.len()), (4, 4), "JS loopCut 4/4");
    assert_eq!((inf.verts, inf.faces, inf.tris), (12, 10, 20), "JS loopCut info 12/10/20");
    // bridge two facing squares (second reversed) -> 4 faces, 8 verts/6 faces/area 6/volume -1/12 tris
    let mut m = Mesh::new();
    let a: Vec<i32> =
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]].iter().map(|p| m.add_vertex(p[0], p[1], p[2])).collect();
    let b: Vec<i32> =
        [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]].iter().map(|p| m.add_vertex(p[0], p[1], p[2])).collect();
    m.add_face(&a, -1).unwrap();
    m.add_face(&[b[3], b[2], b[1], b[0]], -1).unwrap();
    let open: Vec<i32> = (0..m.nh as i32).filter(|x| !m.he_dead(*x) && m.half_edge_twin(*x) < 0).collect();
    // same-facing squares fail in the JS
    let made = bridge_loops(&mut m, &open).unwrap();
    let inf = m.info();
    assert_eq!(made.len(), 4, "JS bridge 4 faces");
    assert_eq!((m.vertex_count(), m.face_count(), inf.tris), (8, 6, 12), "JS bridge counts");
    assert!((inf.area - 6.0).abs() < 1e-9 && (inf.volume.unwrap_or(0.0) + 1.0).abs() < 1e-9, "JS bridge area 6 volume -1");
}

fn plate() -> Mesh {
    let mut m = Mesh::new();
    let mut ids = vec![];
    for j in 0..5 {
        for i in 0..5 {
            ids.push(m.add_vertex(i as f64, j as f64, 0.0));
        }
    }
    for j in 0..4u32 {
        for i in 0..4u32 {
            let at = |ii: u32, jj: u32| ids[(jj * 5 + ii) as usize];
            let f = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            m.add_face(&f, -1).unwrap();
        }
    }
    // face id = j*4+i; the centre 2x2 block of cells (ids 5, 6, 9, 10)
    m.remove_faces(&[5, 6, 9, 10], false);
    m
}

#[test]
fn spin_bisect_knife_gridfill_oracle() {
    use cc_m3d::mesh_ops::{KnifePoint, bisect, grid_fill, knife, spin};
    // spin full face
    let (mut m, _ids) = cube();
    let r = spin(&mut m, &[1], &[], [0.5, 0.5, 0.0], [0.0, 0.0, 1.0], std::f64::consts::TAU, 4).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), inf.verts, inf.faces, inf.tris), (4, 24, 21, 42), "JS spin full 4/24/21/42");
    assert!((inf.area - 13.0).abs() < 1e-9, "JS spin full area 13");
    // spin half face
    let (mut m, _ids) = cube();
    let r = spin(&mut m, &[1], &[], [0.5, 0.5, 0.0], [0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2, 2).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), inf.verts, inf.faces, inf.tris), (4, 20, 15, 30), "JS spin half 4/20/15/30");
    assert!((inf.area - 8.267766953).abs() < 1e-8, "JS spin half area 8.267766953");
    // spin open edges full and half
    let quad = || -> Mesh {
        let mut m = Mesh::new();
        let ids: Vec<i32> =
            [[1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [-1.0, 0.0, 1.0], [-1.0, 0.0, 0.0]].iter().map(|p| m.add_vertex(p[0], p[1], p[2])).collect();
        m.add_face(&ids, -1).unwrap();
        m
    };
    let mut m = quad();
    let open: Vec<i32> = (0..m.nh as i32).filter(|h| !m.he_dead(*h) && m.half_edge_twin(*h) < 0).collect();
    let r = spin(&mut m, &[], &open, [0.0; 3], [0.0, 0.0, 1.0], std::f64::consts::TAU, 4).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), inf.verts, inf.faces, inf.tris), (4, 20, 17, 34), "JS spin edges full 4/20/17/34");
    assert!((inf.area - 25.313708499).abs() < 1e-8, "JS spin edges full area 25.313708499");
    let mut m = quad();
    let open: Vec<i32> = (0..m.nh as i32).filter(|h| !m.he_dead(*h) && m.half_edge_twin(*h) < 0).collect();
    let r = spin(&mut m, &[], &open, [0.0; 3], [0.0, 0.0, 1.0], std::f64::consts::PI, 2).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), inf.verts, inf.faces, inf.tris), (4, 12, 9, 18), "JS spin edges half 4/12/9/18");
    assert!((inf.area - 13.656854249).abs() < 1e-8, "JS spin edges half area 13.656854249");
    // bisect all cube faces mid-plane
    let (mut m, _ids) = cube();
    let r = bisect(&mut m, &[0, 1, 2, 3, 4, 5], [0.0, 0.0, 0.5], [0.0, 0.0, 1.0]).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), r.edges.len()), (4, 4), "JS bisect all 4/4");
    assert_eq!((inf.verts, inf.faces, inf.tris), (12, 10, 20), "JS bisect all info 12/10/20");
    assert!((inf.area - 6.0).abs() < 1e-9 && (inf.volume.unwrap_or(0.0) - 1.0).abs() < 1e-9, "JS bisect all area 6 volume 1");
    // bisect one face
    let (mut m, _ids) = cube();
    let r = bisect(&mut m, &[2], [0.5, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), r.edges.len()), (2, 1), "JS bisect one 2/1");
    assert_eq!((inf.verts, inf.faces, inf.tris), (10, 7, 16), "JS bisect one info 10/7/16");
    assert!((inf.area - 6.0).abs() < 1e-9 && (inf.volume.unwrap_or(0.0) - 1.0).abs() < 1e-9, "JS bisect one area 6 volume 1");
    // knife across vertical edge midpoints
    let (mut m, ids) = cube();
    let h1 = m.find_he(ids[0], ids[4]);
    let h2 = m.find_he(ids[2], ids[6]);
    let r = knife(&mut m, &[KnifePoint::Edge { h: h1, s: 0.5 }, KnifePoint::Edge { h: h2, s: 0.5 }], [0.5, -5.0, 0.5]).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), r.edges.len()), (3, 2), "JS knife edges 3/2");
    assert_eq!((inf.verts, inf.faces, inf.tris), (11, 8, 18), "JS knife edges info 11/8/18");
    assert!((inf.area - 6.0).abs() < 1e-9 && (inf.volume.unwrap_or(0.0) - 1.0).abs() < 1e-9, "JS knife edges area 6 volume 1");
    // knife between two vertices
    let (mut m, ids) = cube();
    let r = knife(&mut m, &[KnifePoint::Vert(ids[0]), KnifePoint::Vert(ids[6])], [5.0, -5.0, 5.0]).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), r.edges.len()), (0, 1), "JS knife verts 0/1");
    assert_eq!((inf.verts, inf.faces, inf.tris), (8, 7, 12), "JS knife verts info 8/7/12");
    // gridFill the 8-edge square hole of a 5x5 plate
    let hole_edges = |m: &Mesh| -> Vec<i32> {
        (0..m.nh as i32)
            .filter(|h| {
                !m.he_dead(*h)
                    && m.half_edge_twin(*h) < 0
                    && [(m.half_edge_vertex(*h)), m.half_edge_next_v(*h)].iter().all(|v| {
                        let p = m.pos(*v);
                        p[0] >= 1.0
                            && p[0] <= 3.0
                            && p[1] >= 1.0
                            && p[1] <= 3.0
                            && (p[0] == 1.0 || p[0] == 3.0 || p[1] == 1.0 || p[1] == 3.0)
                    })
            })
            .collect()
    };
    let mut m = plate();
    let open = hole_edges(&m);
    assert_eq!(open.len(), 8, "plate hole 8 edges");
    let faces = grid_fill(&mut m, &open, &[], 0, 0).unwrap();
    let inf = m.info();
    assert_eq!(faces.len(), 4, "JS gridfill default 4 faces");
    assert_eq!((inf.verts, inf.faces, inf.tris), (25, 16, 32), "JS gridfill default info 25/16/32");
    assert!((inf.area - 16.0).abs() < 1e-9, "JS gridfill default area 16");
    let mut m = plate();
    let open = hole_edges(&m);
    let faces = grid_fill(&mut m, &open, &[], 1, 1).unwrap();
    let inf = m.info();
    assert_eq!(faces.len(), 3, "JS gridfill span1 off1 3 faces");
    assert_eq!((inf.verts, inf.faces, inf.tris), (24, 15, 30), "JS gridfill span1 off1 info 24/15/30");
    assert!((inf.area - 16.0).abs() < 1e-9, "JS gridfill span1 off1 area 16");
}

#[test]
fn subdiv_loopcut_more_oracle() {
    // subdivide cube face 0 with 2 cuts
    let (mut m, _ids) = cube();
    let r = subdivide(&mut m, &[], &[0], 2).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), r.faces.len(), r.touched.len()), (12, 9, 13), "JS subdiv face cuts2 12/9/13");
    assert_eq!((inf.verts, inf.faces, inf.tris), (20, 14, 36), "JS subdiv face cuts2 info 20/14/36");
    assert!((inf.area - 6.0).abs() < 1e-9 && (inf.volume.unwrap_or(0.0) - 1.0).abs() < 1e-9, "JS subdiv face area 6 volume 1");
    // single quad 2 cuts
    let mut m = Mesh::new();
    let ids: Vec<i32> =
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]].iter().map(|p| m.add_vertex(p[0], p[1], p[2])).collect();
    m.add_face(&ids, -1).unwrap();
    let r = subdivide(&mut m, &[], &[0], 2).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), r.faces.len()), (12, 9), "JS subdiv quad cuts2 12/9");
    let mut vs = r.verts.clone();
    vs.sort_unstable();
    assert_eq!(vs, (4..16).collect::<Vec<i32>>(), "JS subdiv quad cuts2 verts 4..15");
    assert_eq!((inf.verts, inf.faces, inf.tris), (16, 9, 18), "JS subdiv quad info 16/9/18");
    assert!((inf.area - 1.0).abs() < 1e-9, "JS subdiv quad area 1");
    // single triangle 1 cut
    let tri = || -> Mesh {
        let mut m = Mesh::new();
        let ids: Vec<i32> = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].iter().map(|p| m.add_vertex(p[0], p[1], p[2])).collect();
        m.add_face(&ids, -1).unwrap();
        m
    };
    let mut m = tri();
    let r = subdivide(&mut m, &[], &[0], 1).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), r.faces.len()), (3, 4), "JS subdiv tri cuts1 3/4");
    assert_eq!((inf.verts, inf.faces, inf.tris), (6, 4, 4), "JS subdiv tri info 6/4/4");
    assert!((inf.area - 0.5).abs() < 1e-9, "JS subdiv tri area 0.5");
    // single triangle 2 cuts: outline gains the points, one face
    let mut m = tri();
    let r = subdivide(&mut m, &[], &[0], 2).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), r.faces.len()), (6, 0), "JS subdiv tri cuts2 6/0");
    assert_eq!((inf.verts, inf.faces, inf.tris), (9, 1, 7), "JS subdiv tri cuts2 info 9/1/7");
    assert!((inf.area - 0.5).abs() < 1e-9, "JS subdiv tri cuts2 area 0.5");
    // loopCut 2 cuts
    let (mut m, ids) = cube();
    let h = m.find_he(ids[0], ids[1]);
    let r = loop_cut(&mut m, h, 2, 0.0).unwrap();
    let inf = m.info();
    assert_eq!((r.verts.len(), r.edges.len()), (8, 12), "JS loopCut cuts2 8/12");
    assert_eq!((inf.verts, inf.faces, inf.tris), (16, 14, 28), "JS loopCut cuts2 info 16/14/28");
    assert!((inf.area - 6.0).abs() < 1e-9 && (inf.volume.unwrap_or(0.0) - 1.0).abs() < 1e-9, "JS loopCut cuts2 area 6 volume 1");
    // loopCut slide 0.3
    let (mut m, ids) = cube();
    let h = m.find_he(ids[0], ids[1]);
    let r = loop_cut(&mut m, h, 1, 0.3).unwrap();
    let mut xs: Vec<f64> = r.verts.iter().map(|v| m.pos(*v)[0]).collect();
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(
        (xs[0] - 0.35).abs() < 1e-9 && (xs[1] - 0.35).abs() < 1e-9 && (xs[2] - 0.65).abs() < 1e-9 && (xs[3] - 0.65).abs() < 1e-9,
        "JS loopCut slide x 0.35/0.65"
    );
    let inf = m.info();
    assert_eq!((inf.verts, inf.faces, inf.tris), (12, 10, 20), "JS loopCut slide info 12/10/20");
    // bridgeLoops refusals: loops differ
    let mut m = Mesh::new();
    let a: Vec<i32> =
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]].iter().map(|p| m.add_vertex(p[0], p[1], p[2])).collect();
    let b: Vec<i32> = [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]].iter().map(|p| m.add_vertex(p[0], p[1], p[2])).collect();
    m.add_face(&a, -1).unwrap();
    m.add_face(&[b[2], b[1], b[0]], -1).unwrap();
    let open: Vec<i32> = (0..m.nh as i32).filter(|x| !m.he_dead(*x) && m.half_edge_twin(*x) < 0).collect();
    assert_eq!(bridge_loops(&mut m, &open).err(), Some("loops_differ"), "JS bridge loops_differ");
}
