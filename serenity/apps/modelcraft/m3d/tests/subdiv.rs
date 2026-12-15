//! Oracle from node with app/mesh/subdiv.js at modelcraft-v0.14.0: subdivide, limitPositions, creaseOf.
use cc_m3d::mesh_ws::{AttrType, Domain, FL_SHARP, Mesh};
use cc_m3d::subdiv::{crease_of, limit_positions, subdivide};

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
fn pts_of(m: &Mesh, n: usize) -> Vec<[f64; 3]> {
    (0..n.min(m.nv)).map(|v| m.pos(v as i32)).collect()
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn subdiv_oracle() {
    let (m, _ids) = cube();
    let r = subdivide(&m, 1, false).unwrap();
    let inf = r.info();
    assert_eq!((r.nv, r.nf, r.nh), (26, 24, 96), "JS cube sub1 26/24/96");
    assert_eq!((inf.verts, inf.faces, inf.tris), (26, 24, 48), "JS cube sub1 info");
    assert!((inf.area - 2.881936078).abs() < 1e-6, "JS cube sub1 area 2.881936078");
    assert!((inf.volume.unwrap_or(0.0) - 0.416666667).abs() < 1e-6, "JS cube sub1 volume 0.416666667");
    let p = pts_of(&r, 9);
    assert!(near(p[0][0], 0.222222222) && near(p[0][2], 0.222222222), "JS cube sub1 v0 0.222222222");
    assert!(near(p[2][0], 0.777777778) && near(p[2][1], 0.777777778) && near(p[2][2], 0.222222222), "JS cube sub1 v2");
    assert!(near(p[8][0], 0.125) && near(p[8][1], 0.5) && near(p[8][2], 0.125), "JS cube sub1 v8 0.125,0.5,0.125");
    let r2 = subdivide(&m, 2, false).unwrap();
    let inf = r2.info();
    assert_eq!((r2.nv, r2.nf, r2.nh), (98, 96, 384), "JS cube sub2 98/96/384");
    assert_eq!((inf.verts, inf.faces, inf.tris), (98, 96, 192), "JS cube sub2 info");
    assert!((inf.area - 2.431929488).abs() < 1e-6, "JS cube sub2 area 2.431929488");
    assert!((inf.volume.unwrap_or(0.0) - 0.350117206).abs() < 1e-6, "JS cube sub2 volume 0.350117206");
    let f = subdivide(&m, 1, true).unwrap();
    let inf = f.info();
    assert_eq!((f.nv, f.nf, f.nh), (26, 24, 96), "JS cube flat counts");
    assert!((inf.area - 6.0).abs() < 1e-9 && (inf.volume.unwrap_or(0.0) - 1.0).abs() < 1e-9, "JS cube flat area 6 volume 1");
    // limit positions of the subdivided cube
    let lim = limit_positions(&r);
    assert_eq!(lim.len(), 26 * 3, "JS limit length");
    assert!(near(lim[0], 0.25) && near(lim[1], 0.25) && near(lim[2], 0.25), "JS limit v0 0.25");
    assert!(near(lim[6], 0.75) && near(lim[7], 0.75) && near(lim[8], 0.25), "JS limit v2 0.75,0.25,0.25");
    assert!(
        near(lim[8 * 3], 0.195216049) && near(lim[8 * 3 + 1], 0.5) && near(lim[8 * 3 + 2], 0.195216049),
        "JS limit v8 0.195216049,0.5,0.195216049"
    );
    // open quad
    let mut q = Mesh::new();
    let ids: Vec<i32> =
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]].iter().map(|p| q.add_vertex(p[0], p[1], p[2])).collect();
    q.add_face(&ids, -1).unwrap();
    let rq = subdivide(&q, 1, false).unwrap();
    let inf = rq.info();
    assert_eq!((rq.nv, rq.nf, rq.nh), (9, 4, 16), "JS quad sub1 9/4/16");
    assert!((inf.area - 1.0).abs() < 1e-9 && inf.volume.is_none(), "JS quad sub1 area 1 open");
    let pp = pts_of(&rq, 9);
    assert!(near(pp[4][0], 0.5) && near(pp[4][1], 0.0), "JS quad sub1 v4 0.5,0,0");
    assert!(near(pp[8][0], 0.5) && near(pp[8][1], 0.5), "JS quad sub1 v8 0.5,0.5,0");
    assert!(crease_of(&q, 0).is_infinite(), "JS crease open Infinity");
    // crease layer on edge 0-1 of the cube
    let (mut m, ids) = cube();
    assert_eq!(crease_of(&m, 0), 0.0, "JS crease closed cube 0");
    m.add_attr("crease", Domain::Edge, 1, AttrType::F32, 0.0).unwrap();
    let h = m.find_he(ids[0], ids[1]);
    m.set_attr("crease", h, &[1.0]).unwrap();
    assert_eq!(crease_of(&m, h), 4.0, "JS creaseOf edge 4");
    let rc = subdivide(&m, 1, false).unwrap();
    let inf = rc.info();
    assert_eq!((rc.nv, rc.nf, rc.nh), (26, 24, 96), "JS cube crease1 sub1 counts");
    assert!((inf.area - 2.997503862).abs() < 1e-6, "JS cube crease1 sub1 area 2.997503862");
    assert!((inf.volume.unwrap_or(0.0) - 0.428240741).abs() < 1e-6, "JS cube crease1 sub1 volume 0.428240741");
    let cl = rc.attr_array("crease").unwrap()[..rc.nh].to_vec();
    assert_eq!(cl.len(), 96, "JS cube crease1 layer length");
    let nz: Vec<(usize, f64)> = cl.iter().enumerate().filter(|(_, v)| **v != 0.0).map(|(i, v)| (i, *v)).collect();
    assert_eq!(nz.len(), 4, "JS cube crease1 layer 4 nonzero");
    assert!(nz.iter().all(|(_, v)| near(*v, 0.75)), "JS cube crease1 layer values 0.75");
    assert_eq!(nz.iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![3, 12, 32, 39], "JS cube crease1 layer indices");
    let rc2 = subdivide(&m, 2, false).unwrap();
    let inf = rc2.info();
    assert_eq!((rc2.nv, rc2.nf, rc2.nh), (98, 96, 384), "JS cube crease1 sub2 counts");
    assert!((inf.area - 2.54736332).abs() < 1e-6, "JS cube crease1 sub2 area 2.54736332");
    assert!((inf.volume.unwrap_or(0.0) - 0.369161179).abs() < 1e-6, "JS cube crease1 sub2 volume 0.369161179");
    let p2 = pts_of(&rc2, 9);
    assert!(near(p2[0][0], 0.24537037) && near(p2[0][1], 0.224537037) && near(p2[0][2], 0.224537037), "JS cube crease1 sub2 v0");
    assert!(near(p2[8][0], 0.178385417) && near(p2[8][1], 0.498046875) && near(p2[8][2], 0.176432292), "JS cube crease1 sub2 v8");
    // layers, mat and flags
    let (mut m, _ids) = cube();
    m.add_attr("uv", Domain::Corner, 2, AttrType::F32, 0.0).unwrap();
    m.add_attr("w", Domain::Vertex, 1, AttrType::F32, 0.0).unwrap();
    m.add_attr("fq", Domain::Face, 1, AttrType::F32, 0.0).unwrap();
    for f in 0..m.nf as i32 {
        for (k, h) in m.face_corners(f).into_iter().enumerate() {
            m.set_attr("uv", h, &[f as f64 + k as f64 / 10.0, 1.0 - k as f64 / 10.0]).unwrap();
        }
        m.set_attr("fq", f, &[f as f64 * 2.0 + 1.0]).unwrap();
    }
    for v in 0..m.nv as i32 {
        m.set_attr("w", v, &[v as f64 + 0.5]).unwrap();
    }
    m.set_face_mat(0, 2);
    let r = subdivide(&m, 1, false).unwrap();
    assert_eq!((r.nv, r.nf), (26, 24), "JS attrs counts");
    assert!((r.info().area - 2.881936078).abs() < 1e-6, "JS attrs area");
    let uv = r.attr_array("uv").unwrap().to_vec();
    let want_uv = [0.0, 1.0, 0.05, 0.95, 0.15, 0.85, 0.15, 0.85];
    for (i, w) in want_uv.iter().enumerate() {
        assert!(near(uv[i], *w), "JS attrs uv[{i}] {w}");
    }
    let uv_sum: f64 = uv.iter().sum();
    assert!((uv_sum - 336.0).abs() < 1e-3, "JS attrs uv sum 336");
    let w = r.attr_array("w").unwrap().to_vec();
    let want_w = [0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 2.0, 3.0];
    for (i, x) in want_w.iter().enumerate() {
        assert!(near(w[i], *x), "JS attrs w[{i}] {x}");
    }
    let fq = r.attr_array("fq").unwrap().to_vec();
    assert_eq!(&fq[..6], &[1.0, 1.0, 1.0, 1.0, 3.0, 3.0], "JS attrs fq first6 1,1,1,1,3,3");
    assert_eq!(r.face_mat_index(0), 2, "JS attrs mat0 2");
    // sharp edge flag carried to the two new edges
    let (mut m, ids) = cube();
    let h = m.find_he(ids[0], ids[1]);
    m.set_edge_flag(h, FL_SHARP, true);
    let r = subdivide(&m, 1, false).unwrap();
    let nsharp = (0..r.nh).filter(|h| !r.he_dead(*h as i32) && (r.half_edge_flag(*h as i32) & FL_SHARP) != 0).count();
    assert_eq!(nsharp, 4, "JS sharp halves 4");
    assert!((r.info().area - 2.881936078).abs() < 1e-6, "JS sharp area unchanged");
}
