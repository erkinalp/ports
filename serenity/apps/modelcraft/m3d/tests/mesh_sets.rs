//! Oracle from node with app/mesh/sets.js at modelcraft-v0.14.0: cleanName, create/list/members, add/take/assign,
//! rename/dropEmpty, delete, duplicate refusal.

use cc_m3d::mesh_sets::{
    add_to_set, assign_set, clean_name, create_set, delete_set, drop_empty, list_sets, members, rename_set, take_from_set,
};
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
    let faces = [[0usize, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];
    for f in faces {
        m.add_face(&f.iter().map(|&i| ids[i]).collect::<Vec<_>>(), -1).unwrap();
    }
    (m, ids)
}

#[test]
fn mesh_sets_oracle() {
    assert_eq!(clean_name(" My Set! "), "my-set", "JS cleanName");
    assert_eq!(clean_name("A b/C"), "a-bc");
    assert_eq!(clean_name("123abc"), "123abc");
    assert_eq!(clean_name(""), "");
    let (mut m, _ids) = cube();
    let name = create_set(&mut m, " My Set! ", "vert", &[0, 1]).unwrap();
    m.add_attr("uv", cc_m3d::mesh_ws::Domain::Corner, 2, cc_m3d::mesh_ws::AttrType::F32, 0.0).unwrap();
    let fname = create_set(&mut m, "faces one", "face", &[0, 2]).unwrap();
    assert_eq!((name.as_str(), fname.as_str()), ("my-set", "faces-one"));
    let list = list_sets(&m);
    assert_eq!(list.len(), 2, "JS two sets");
    // sorted by name: faces-one then my-set
    assert_eq!(list[0].name, "faces-one");
    assert_eq!((list[0].kind, list[0].attr.as_str(), list[0].count), ("face", "set.f.faces-one", 2));
    assert_eq!((list[1].name.as_str(), list[1].kind, list[1].attr.as_str(), list[1].count), ("my-set", "vert", "set.v.my-set", 2));
    assert_eq!(members(&m, "my-set").unwrap(), vec![0, 1], "JS members [0,1]");
    add_to_set(&mut m, "my-set", &[2]).unwrap();
    assert_eq!(members(&m, "my-set").unwrap().len(), 3);
    take_from_set(&mut m, "my-set", &[0]).unwrap();
    assert_eq!(members(&m, "my-set").unwrap(), vec![1, 2], "JS after take [1,2]");
    assign_set(&mut m, "my-set", &[3]).unwrap();
    assert_eq!(members(&m, "my-set").unwrap(), vec![3], "JS assign [3]");
    let rn = rename_set(&mut m, "faces-one", "renamed f").unwrap();
    assert_eq!(rn, "renamed-f");
    assert!(drop_empty(&mut m).is_empty(), "JS dropped []");
    let names: Vec<(String, &str, usize)> = list_sets(&m).into_iter().map(|s| (s.name, s.kind, s.count)).collect();
    assert_eq!(names, vec![("my-set".to_string(), "vert", 1), ("renamed-f".to_string(), "face", 2)], "JS names after rename");
    delete_set(&mut m, "renamed-f").unwrap();
    let left: Vec<(String, usize)> = list_sets(&m).into_iter().map(|s| (s.name, s.count)).collect();
    assert_eq!(left, vec![("my-set".to_string(), 1)], "JS left");
    assert_eq!(create_set(&mut m, "x", "vert", &[0]).unwrap(), "x");
    assert_eq!(create_set(&mut m, "x", "vert", &[0]).err(), Some("set_exists"), "JS DUP set_exists");
}
