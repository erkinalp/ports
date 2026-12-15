//! app/mesh.js core oracle (modelcraft-v0.14.0): a cube built with addVertex/addFace, flags/attrs/normals/info,
//! removeFaces, the delta undo journal (begin/end/goto) and replaceFaces (a quad split into four triangles).

use cc_m3d::mesh_ws::{AddFace, AttrType, Domain, FL_HIDE, FL_SHARP, Mesh};

fn cube() -> (Mesh, Vec<i32>, Vec<i32>) {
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
    let fids: Vec<i32> = faces.iter().map(|f| m.add_face(&f.iter().map(|&i| ids[i]).collect::<Vec<_>>(), -1).unwrap()).collect();
    (m, ids, fids)
}

#[test]
fn mesh_ws_core_oracle() {
    let (mut m, ids, fids) = cube();
    // BASE: JS nv 8, nh 24, nf 6; counts 8/12/24/6; findHe(0,1)=8; sharp carries to the twin; uv; normals; info
    assert_eq!((m.nv, m.nh, m.nf), (8, 24, 6));
    assert_eq!((m.vertex_count(), m.edge_count(), m.corner_count(), m.face_count()), (8, 12, 24, 6));
    m.add_attr("uv", Domain::Corner, 2, AttrType::F32, 0.0).unwrap();
    m.set_uv(0, 0.25, 0.5).unwrap();
    let h = m.find_he(ids[0], ids[1]);
    assert_eq!(h, 8, "JS findHe(0,1)=8");
    m.set_edge_flag(h, FL_SHARP, true);
    let twin = m.find_he(ids[1], ids[0]);
    assert!(m.edge_flag(twin, FL_SHARP), "JS: sharp on both halves");
    assert_eq!(m.uv(0), Some([0.25, 0.5]), "JS uv [0.25,0.5]");
    let n = m.face_normal(fids[0]);
    assert!((n[0]).abs() < 1e-9 && (n[1]).abs() < 1e-9 && (n[2] + 1.0).abs() < 1e-9, "JS normal (0,0,-1): {n:?}");
    let c = m.face_center(fids[0]);
    assert!((c[0] - 0.5).abs() < 1e-12 && (c[1] - 0.5).abs() < 1e-12 && c[2].abs() < 1e-12, "JS center (0.5,0.5,0)");
    let inf = m.info();
    assert_eq!((inf.verts, inf.faces, inf.edges, inf.boundary, inf.loose, inf.closed, inf.tris), (8, 6, 12, 0, 0, true, 12));
    assert!((inf.area - 6.0).abs() < 1e-9 && (inf.volume.unwrap_or(0.0) - 1.0).abs() < 1e-9, "JS area 6, volume 1");
    // REMOVE: removing face 0 leaves 8 verts, 5 faces, 4 boundary edges, open, no split vertices
    let (mut m2, _i2, _f2) = cube();
    let removed = m2.remove_faces(&[0], false);
    assert!(removed.is_empty(), "JS removed []");
    let inf2 = m2.info();
    assert_eq!((m2.vertex_count(), m2.face_count(), inf2.boundary, inf2.closed), (8, 5, 4, false));
    // UNDO: remove face 0 + move vertex 1 -> state 1; goto 0 restores; goto 1 replays
    let (mut m3, ids3, _f3) = cube();
    m3.begin().unwrap();
    m3.remove_faces(&[0], false);
    m3.set_pos(ids3[1], 2.0, 3.0, 4.0);
    assert!(m3.end(), "JS changed true");
    let st = m3.v;
    assert_eq!(st, 1, "JS state 1");
    let after = m3.info();
    assert_eq!((after.verts, after.faces, after.boundary), (8, 5, 4));
    m3.goto(0).unwrap();
    let back = m3.info();
    assert_eq!((back.verts, back.faces, back.boundary), (8, 6, 0), "JS back [8,6,0]");
    m3.goto(st).unwrap();
    let again = m3.info();
    assert_eq!((again.verts, again.faces, again.boundary), (8, 5, 4), "JS again [8,5,4]");
    assert_eq!(m3.pos(ids3[1]), [2.0, 3.0, 4.0], "JS pos [2,3,4]");
    // REPLACE: split bottom face into four triangles about a new centre vertex -> faces 6..9, no split, closed
    let (mut m4, ids4, fids4) = cube();
    let mid = m4.add_vertex(0.5, 0.5, 0.0);
    m4.begin().unwrap();
    let add = vec![
        AddFace::verts(vec![ids4[0], ids4[3], mid]),
        AddFace::verts(vec![ids4[3], ids4[2], mid]),
        AddFace::verts(vec![ids4[2], ids4[1], mid]),
        AddFace::verts(vec![ids4[1], ids4[0], mid]),
    ];
    let r = m4.replace_faces(&[fids4[0]], &add, true).unwrap();
    m4.end();
    assert_eq!(r.faces, vec![6, 7, 8, 9], "JS faces [6,7,8,9]");
    assert!(r.split.is_empty(), "JS split []");
    let inf4 = m4.info();
    assert_eq!((m4.vertex_count(), m4.face_count(), inf4.boundary, inf4.closed), (9, 9, 0, true), "JS verts 9, faces 9, closed");
}

#[test]
fn mesh_ws_files_oracle() {
    // node oracle against app/mesh.js: cube + uv corner attr + paint 'a' on face 0 + face 0 hidden
    let (mut m, _ids, _fids) = cube();
    m.add_attr("uv", Domain::Corner, 2, AttrType::F32, 0.0).unwrap();
    m.set_uv(0, 0.25, 0.5).unwrap();
    let pi = m.paint_index("a").unwrap();
    m.set_face_mat(0, pi);
    m.set_face_flag(0, FL_HIDE, true);
    let j = m.to_json();
    let mut keys: Vec<String> = j.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, vec!["attrs", "fc", "ff", "fi", "fm", "format", "nf", "nv", "p", "paints"], "JS JSON keys");
    assert_eq!((j["nv"].as_u64().unwrap(), j["nf"].as_u64().unwrap()), (8, 6));
    assert_eq!(j["paints"], serde_json::json!(["a"]));
    assert_eq!(j["attrs"][0]["name"], "uv");
    assert_eq!(j["attrs"][0]["domain"], "corner");
    assert_eq!((j["attrs"][0]["size"].as_u64().unwrap(), j["attrs"][0]["type"].as_str().unwrap()), (2, "f32"));
    let m2 = Mesh::from_json(&j, &|_| true).unwrap();
    assert_eq!(m2.info().verts, 8, "JS fromJSON verts 8");
    assert_eq!(m2.face_count(), 6, "JS fromJSON faces 6");
    assert_eq!(m2.face_paint(0).as_deref(), Some("a"), "JS paint a");
    assert_eq!(m2.uv(0), Some([0.25, 0.5]), "JS uv survives JSON");
    // ARRAYS: fc all 4, fi first face 0,3,2,1, fm [0,-1,...], ff [4,0,...], uv 48 numbers, uv0 [0.25,0.5]
    let arr = m.to_arrays();
    assert_eq!((arr.nv, arr.nf), (8, 6));
    assert_eq!(arr.fc, vec![4, 4, 4, 4, 4, 4]);
    assert_eq!(&arr.fi[..4], &[0, 3, 2, 1], "JS fi first face");
    assert_eq!(&arr.fm[..2], &[0, -1], "JS fm");
    assert_eq!(&arr.ff[..2], &[4, 0], "JS ff");
    assert_eq!(arr.attrs[0].data.len(), 48, "JS uv data 48 numbers");
    let m3 = Mesh::from_arrays(&arr).unwrap();
    assert_eq!(m3.face_count(), 6, "JS fromArrays faces 6");
    assert_eq!(m3.uv(0), Some([0.25, 0.5]));
    // APPEND: empty.appendMesh(m2) -> verts 0, 6 faces, 8 verts, closed, area 6, volume ~1, 12 tris
    let mut empty = Mesh::new();
    let ap = empty.append_mesh(&m2).unwrap();
    assert_eq!((ap.verts, ap.faces.len()), (0, 6), "JS append verts 0, faces 6");
    let inf = empty.info();
    assert_eq!((empty.vertex_count(), empty.face_count(), inf.closed, inf.tris), (8, 6, true, 12));
    assert!((inf.area - 6.0).abs() < 1e-9 && (inf.volume.unwrap_or(0.0) - 1.0).abs() < 1e-9);
    // STATE: toState nv/nh/nf 8/24/6; fromState info and paint
    let st = m.to_state().unwrap();
    assert_eq!((st.nv, st.nh, st.nf), (8, 24, 6), "JS state 8/24/6");
    let m4 = Mesh::from_state(&st);
    let inf4 = m4.info();
    assert_eq!((inf4.verts, inf4.faces, inf4.area, inf4.tris), (8, 6, 6.0, 12));
    assert_eq!(m4.face_paint(0).as_deref(), Some("a"));
    // clone keeps the shape
    let c = m.clone_mesh();
    assert_eq!(c.info().verts, 8, "JS clone verts 8");
    assert_eq!(c.face_count(), 6);
}

#[test]
fn mesh_ws_helpers_oracle() {
    // node oracle: cube slotCopy/shape + slotHash "17mirr3.8.24.6"; two edits (move vertex 1, remove face 0 + paint a);
    // pathSteps(0) -> two dir=1 steps; applySteps on a fresh cube reaches the same state and hash "1eabsic.8.24.6"
    let (m, ids, _f) = cube();
    let sc = m.slot_copy();
    assert_eq!((sc.nv, sc.nh, sc.nf, sc.cap), (8, 24, 6, [8, 24, 6]), "JS slotCopy shape");
    assert_eq!(m.slot_hash(), "17mirr3.8.24.6", "JS slotHash");
    let mut m = m;
    m.begin().unwrap();
    m.set_pos(ids[1], 2.0, 3.0, 4.0);
    m.end();
    m.begin().unwrap();
    m.remove_faces(&[0], false);
    let pi = m.paint_index("a").unwrap();
    m.set_face_mat(1, pi);
    m.end();
    let steps = m.path_steps(0).expect("JS pathSteps(0) is two steps");
    assert_eq!(steps.len(), 2, "JS steps 2");
    assert_eq!(steps[0].dir, 1);
    assert_eq!(steps[0].c, vec![0, 0, 0], "JS first step c [0,0,0]");
    assert_eq!(steps[0].i, vec![3, 4, 5], "JS first step i [3,4,5]");
    assert_eq!(steps[0].val, vec![2.0, 3.0, 4.0], "JS first step val [2,3,4]");
    assert!(steps[0].cn.is_empty() && steps[0].ops.is_empty());
    assert_eq!(steps[1].dir, 1);
    assert_eq!(steps[1].c.len(), 18, "JS second step 18 writes");
    assert_eq!(steps[1].ops.len(), 1);
    assert_eq!(steps[1].ops[0].at, 17);
    assert_eq!(steps[1].ops[0].value, "a");
    assert!(m.path_steps(m.v).unwrap().is_empty(), "JS pathSteps(current) []");
    let (mut copy, ids2, _f2) = cube();
    copy.apply_steps(&steps).unwrap();
    assert_eq!(copy.pos(ids2[1]), [2.0, 3.0, 4.0], "JS apply pos [2,3,4]");
    assert_eq!(copy.face_count(), 5, "JS apply faces 5");
    assert_eq!(copy.face_paint(1).as_deref(), Some("a"), "JS apply paint a");
    assert_eq!(copy.slot_hash(), "1eabsic.8.24.6", "JS apply hash");
}
