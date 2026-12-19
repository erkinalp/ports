//! Oracle from node with app/mesh/ops.js at modelcraft-v0.14.0: extrudeRegion/Individual/Edges and insetFaces.
use cc_m3d::mesh_ops::{extrude_edges, extrude_individual, extrude_region, inset_faces};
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
fn grid() -> (Mesh, Vec<i32>) {
    let mut m = Mesh::new();
    let ids: Vec<i32> = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [2.0, 1.0, 0.0]]
        .iter()
        .map(|p| m.add_vertex(p[0], p[1], p[2]))
        .collect();
    m.add_face(&[ids[0], ids[3], ids[4], ids[1]], -1).unwrap();
    m.add_face(&[ids[1], ids[4], ids[5], ids[2]], -1).unwrap();
    (m, ids)
}
fn info(m: &Mesh) -> (usize, usize, f64, Option<f64>, usize) {
    let i = m.info();
    (i.verts, i.faces, i.area, i.volume, i.tris)
}

#[test]
fn extrude_inset_oracle() {
    let (mut m, _ids) = cube();
    let r = extrude_region(&mut m, &[0]).unwrap();
    assert_eq!((r.verts.len(), r.faces.len(), r.sides.len()), (4, 1, 4), "JS region 4/1/4");
    assert!((r.normal[2] + 1.0).abs() < 1e-9, "JS region normal [0,0,-1]");
    let (v, f, a, vol, tr) = info(&m);
    assert_eq!((v, f, tr), (12, 10, 20), "JS region counts");
    assert!((a - 6.0).abs() < 1e-9 && (vol.unwrap_or(0.0) - 1.0).abs() < 1e-9, "JS region area 6 volume 1");
    let (mut m, _ids) = cube();
    let r = extrude_individual(&mut m, &[0, 1]).unwrap();
    assert_eq!((r.verts.len(), r.faces.len()), (8, 10), "JS individual 8/10");
    let (v, f, a, vol, tr) = info(&m);
    assert_eq!((v, f, tr), (16, 14, 28), "JS individual counts");
    assert!((a - 6.0).abs() < 1e-9 && (vol.unwrap_or(0.0) - 1.0).abs() < 1e-9, "JS individual area 6 volume 1");
    let (mut m, _ids) = grid();
    let open: Vec<i32> = (0..m.nh as i32).filter(|h| !m.he_dead(*h) && m.half_edge_twin(*h) < 0).collect();
    let r = extrude_edges(&mut m, &[open[0]]).unwrap();
    assert_eq!(r.verts.len(), 2, "JS edges verts 2");
    let (v, f, a, vol, tr) = info(&m);
    assert_eq!((v, f, tr, vol.is_none()), (8, 3, 6, true), "JS edges counts and open volume");
    assert!((a - 2.0).abs() < 1e-9, "JS edges area 2");
    let (mut m, _ids) = cube();
    let r = inset_faces(&mut m, &[0], 0.1, 0.0, false).unwrap();
    assert_eq!((r.faces.len(), r.band.len()), (1, 4), "JS inset region 1/4");
    let (v, f, a, vol, tr) = info(&m);
    assert_eq!((v, f, tr), (12, 10, 20), "JS inset counts");
    assert!((a - 6.0).abs() < 1e-9 && (vol.unwrap_or(0.0) - 1.0).abs() < 1e-9, "JS inset area 6 volume 1");
    let (mut m, _ids) = cube();
    let r = inset_faces(&mut m, &[0, 1], 0.1, 0.05, true).unwrap();
    assert_eq!((r.faces.len(), r.band.len()), (2, 8), "JS inset individual 2/8");
    let (v, f, a, vol, tr) = info(&m);
    assert_eq!((v, f, tr), (16, 14, 28), "JS inset individual counts");
    assert!((a - 6.085).abs() < 1e-3, "JS inset individual area 6.085, got {a}");
    assert!((vol.unwrap_or(0.0) - 1.0813).abs() < 1e-3, "JS inset individual volume 1.0813, got {vol:?}");
}
