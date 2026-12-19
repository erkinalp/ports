//! Oracle from node with app/mesh/ops.js at modelcraft-v0.14.0: vertexNormals, newVert, smoothVerts, mergeByDistance.
use cc_m3d::mesh_ops::{merge_by_distance, new_vert, smooth_verts, vertex_normals};
use cc_m3d::mesh_ws::Mesh;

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
fn mesh_ops_oracle() {
    let (m, _ids) = tetra();
    let n = vertex_normals(&m, None);
    // JS: vertex 0 normal (-0.57735,-0.57735,-0.57735), v1 (1,0,0), v2 (0,1,0), v3 (0,0,1)
    let want = [-0.577350269, -0.577350269, -0.577350269, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    for k in 0..want.len() {
        assert!((n[k] - want[k]).abs() < 1e-6, "JS normal at {k}: {} vs {}", n[k], want[k]);
    }
    let (mut m, ids) = tetra();
    let v = new_vert(&mut m, [0.5, 0.5, 0.5], ids[0]);
    assert_eq!((v, m.nv), (4, 5), "JS newVert v 4, nv 5");
    let (mut m, ids) = tetra();
    smooth_verts(&mut m, &[ids[0]], 0.5, 1);
    let p = m.pos(ids[0]);
    for k in 0..3 {
        assert!((p[k] - 1.0 / 6.0).abs() < 1e-6, "JS smooth pos {k}: {} vs 0.166667", p[k]);
    }
    let (mut m, _ids) = tetra();
    let _extra = m.add_vertex(1e-4, 0.0, 0.0);
    let merged = merge_by_distance(&mut m, 0.01, None);
    assert_eq!(merged, 1, "JS merged 1");
    assert_eq!((m.vertex_count(), m.face_count(), m.info().verts), (4, 4, 4), "JS merge result 4/4/4");
}
