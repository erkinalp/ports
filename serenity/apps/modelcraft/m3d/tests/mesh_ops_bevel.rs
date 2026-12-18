//! Oracle from node with app/mesh/ops.js at modelcraft-v0.14.0: bevel one cube edge, 1 and 2 segments.
use cc_m3d::mesh_ops::bevel;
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
fn bevel_oracle() {
    for (segs, faces, verts, vcount, fcount, area, volume, tris) in [
        (1usize, 5usize, 4usize, 10usize, 7usize, 5.9314_f64, 0.995_f64, 16usize),
        (2usize, 8usize, 6usize, 12usize, 10usize, 5.9531_f64, 0.9975_f64, 20usize),
    ] {
        let (mut m, ids) = cube();
        let h = m.find_he(ids[0], ids[1]);
        let r = bevel(&mut m, &[h], &[], 0.1, segs, 0.5).unwrap();
        let inf = m.info();
        assert_eq!((r.faces.len(), r.verts.len()), (faces, verts), "JS segs {segs} faces/verts");
        assert_eq!((m.vertex_count(), m.face_count(), inf.tris), (vcount, fcount, tris), "JS segs {segs} counts");
        assert!((inf.area - area).abs() < 1e-3, "JS segs {segs} area {area}, got {}", inf.area);
        assert!((inf.volume.unwrap_or(0.0) - volume).abs() < 1e-3, "JS segs {segs} volume {volume}, got {:?}", inf.volume);
    }
}
