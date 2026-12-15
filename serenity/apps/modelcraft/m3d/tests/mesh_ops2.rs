//! Oracle from node with app/mesh/ops.js at modelcraft-v0.14.0: dissolve, flip, fill, crease, falloff, shrink/fatten, slide.
use cc_m3d::mesh_ops::{
    apply_slide, crease_of_edges, dissolve_edges, dissolve_faces, falloff_weights, fill, flip_faces, set_crease, shrink_fatten, slide_rails,
};
use cc_m3d::mesh_ws::Mesh;

fn same_cycle(a: &[i32], b: &[i32]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let n = a.len();
    (0..n).any(|r| (0..n).all(|i| a[i] == b[(i + r) % n]))
}
use std::collections::{HashMap, HashSet};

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
fn tetra() -> (Mesh, Vec<i32>) {
    let mut m = Mesh::new();
    let ids: Vec<i32> =
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].iter().map(|p| m.add_vertex(p[0], p[1], p[2])).collect();
    for f in [[0usize, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]] {
        m.add_face(&f.iter().map(|&i| ids[i]).collect::<Vec<_>>(), -1).unwrap();
    }
    (m, ids)
}

#[test]
fn mesh_ops2_oracle() {
    let (mut m, ids) = grid();
    let made = dissolve_faces(&mut m, &[0, 1]);
    assert_eq!(made, vec![2], "JS dissolve made [2]");
    assert_eq!((m.vertex_count(), m.face_count()), (6, 1), "JS 6 verts 1 face");
    assert!((m.info().area - 2.0).abs() < 1e-9);
    assert!(
        same_cycle(&m.face_verts(2), &[ids[0], ids[3], ids[4], ids[5], ids[2], ids[1]]),
        "JS dissolved face order (cyclic): {:?}",
        m.face_verts(2)
    );
    let (mut m, ids) = grid();
    let h = m.find_he(ids[1], ids[4]);
    let made2 = dissolve_edges(&mut m, &[h]);
    assert_eq!(made2, vec![2], "JS dissolveEdges made [2]");
    assert_eq!(m.face_count(), 1, "JS one face");
    // flip both faces -> face 2 normal +Z and first face [1,4,3,0]
    let (mut m, ids) = grid();
    let fl = flip_faces(&mut m, &[0, 1]).unwrap();
    let n = m.face_normal(fl[0]);
    assert_eq!(fl, vec![2, 3], "JS flip faces [2,3]");
    assert!(n[2] > 0.999, "JS flipped normal +Z: {n:?}");
    assert!(
        same_cycle(&m.face_verts(fl[0]), &[ids[1], ids[4], ids[3], ids[0]]),
        "JS flipped face order (cyclic): {:?}",
        m.face_verts(fl[0])
    );
    // fill a hole: remove face 1, fill its open border -> face 2, [0,1,4,3]
    let (mut m, ids) = grid();
    m.remove_faces(&[1], false);
    let edges: Vec<i32> = (0..m.nh as i32).filter(|h| !m.he_dead(*h) && m.half_edge_twin(*h) < 0).collect();
    let filled = fill(&mut m, &[], &edges).unwrap();
    assert_eq!((filled, m.face_count()), (2, 2), "JS fill 2, faces 2");
    assert!(
        same_cycle(&m.face_verts(filled), &[ids[0], ids[1], ids[4], ids[3]]),
        "JS filled face order (cyclic): {:?}",
        m.face_verts(filled)
    );
    // crease
    let (mut m, _) = grid();
    assert_eq!(set_crease(&mut m, &[0, 1], 0.25), 2, "JS set crease 2");
    assert_eq!(crease_of_edges(&m, &[0, 1]), Some(0.25), "JS crease 0.25");
    assert_eq!(crease_of_edges(&m, &[0, 2]), None, "JS differing crease null");
    // falloff on a tetra radius 1.5 smooth: [1,0.2593,0.2593,0.2593]
    let (m, _) = tetra();
    let w = falloff_weights(&m, &[0], 1.5, "smooth", false);
    assert!((w[0] - 1.0).abs() < 1e-9);
    for k in 1..4 {
        assert!((w[k] - 0.2593).abs() < 1e-4, "JS falloff at {k}: {} vs 0.2593", w[k]);
    }
    // shrinkFatten vertex 0 by 0.1 -> (-0.0577,-0.0577,-0.0577)
    let (mut m, ids) = tetra();
    shrink_fatten(&mut m, &[ids[0]], 0.1);
    let p = m.pos(ids[0]);
    for k in 0..3 {
        assert!((p[k] + 0.0577).abs() < 1e-4, "JS shrink {k}: {} vs -0.0577", p[k]);
    }
    // slideRails of the interior grid vertex id 4: a=1, b=3
    let (m, ids) = grid();
    let rails = slide_rails(&m, &[ids[4]]);
    let r = rails.get(&ids[4]).unwrap();
    assert_eq!((r.0, r.1), (ids[1], ids[3]), "JS slide rails a=1 b=3");
    let _ = apply_slide(&mut m.clone(), &HashMap::from([(ids[4], (ids[1], ids[3]))]), 0.5, None);
    let _ = HashSet::<i32>::new();
}
