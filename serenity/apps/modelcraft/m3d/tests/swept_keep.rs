//! swept-solid.js `keepSolid` (0.14 MW.122): the swept triangles kept as a closed group of faces when they read as one.

use cc_m3d::model::Model;
use cc_m3d::wrap::keep_solid;

fn box_tris(lo: [f64; 3], hi: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
    let v = [
        [lo[0], lo[1], lo[2]],
        [hi[0], lo[1], lo[2]],
        [hi[0], hi[1], lo[2]],
        [lo[0], hi[1], lo[2]],
        [lo[0], lo[1], hi[2]],
        [hi[0], lo[1], hi[2]],
        [hi[0], hi[1], hi[2]],
        [lo[0], hi[1], hi[2]],
    ];
    let q = |a: usize, b: usize, c: usize, d: usize| vec![[v[a], v[b], v[c]], [v[a], v[c], v[d]]];
    let mut t = Vec::new();
    t.extend(q(0, 3, 2, 1));
    t.extend(q(4, 5, 6, 7));
    t.extend(q(0, 1, 5, 4));
    t.extend(q(2, 3, 7, 6));
    t.extend(q(1, 2, 6, 5));
    t.extend(q(3, 0, 4, 7));
    t
}

#[test]
fn keep_solid_cube_and_open() {
    let mut m = Model::new();
    let cube = box_tris([0.0, 0.0, 0.0], [0.02, 0.02, 0.02]);
    let id = keep_solid(&mut m, &cube, "Box swept").expect("a closed cube is kept");
    let d = m.defs.get(&id).unwrap();
    assert_eq!(d.name, "Box swept");
    assert_eq!(d.kind, "group");
    assert!((6..=12).contains(&d.faces.len()), "the cube's sides are kept as faces ({})", d.faces.len());
    let info = cc_m3d::solids::solid_info(d);
    assert!(info.closed, "the kept group reads closed");
    assert!((info.volume.unwrap_or(0.0) - 8e-6).abs() < 8e-6 * 1e-3, "the kept volume is the cube's");
    // an open shell cannot be kept as faces (and not as a closed mesh either)
    let open = cube[2..].to_vec();
    assert!(keep_solid(&mut m, &open, "Open").is_none(), "an open shell is refused");
}

#[test]
fn placement_parts_lists_each_face_definition() {
    let mut m = Model::new();
    let cube = box_tris([0.0, 0.0, 0.0], [0.02, 0.02, 0.02]);
    let polys: Vec<serde_json::Value> = cube.iter().map(|t| serde_json::json!([t[0], t[1], t[2]])).collect();
    let a = cc_m3d::mesh::mesh_def(&mut m, &polys, Some("A"), "group", &[]);
    let b = cc_m3d::mesh::mesh_def(&mut m, &polys, Some("B"), "group", &[]);
    let g = m.new_def("group", Some("Both"));
    let gi = m.defs.get_mut(&g).unwrap();
    let _ = cc_m3d::model::place(gi, &a, &cc_m3d::vec::IDENT);
    let _ = cc_m3d::model::place(gi, &b, &cc_m3d::vec::IDENT);
    let root = m.defs.get_mut("root").unwrap();
    let iid = cc_m3d::model::place(root, &g, &cc_m3d::vec::IDENT);
    let d = m.defs.get("root").unwrap();
    let parts = cc_m3d::wrap::placement_parts_tris(&m, d, iid);
    assert_eq!(parts.len(), 2, "two face definitions are two parts");
    assert_eq!(parts.iter().map(|p| p.len()).sum::<usize>(), 24, "all the boxes' triangles come along");
}
