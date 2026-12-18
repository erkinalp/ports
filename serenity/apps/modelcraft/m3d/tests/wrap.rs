//! Ported from the Wrap dialog/placement checks (0.13 MW.105 wrap-dialog.js, print-solid.js solidFromTris /
//! replaceWithPart): points collected in the open group's coordinates, the hull/box placed as a new solid group, the
//! originals kept or replaced.

use cc_m3d::Model;
use cc_m3d::hull::{box_tris, hull_tris};
use cc_m3d::ops::{Sel, add_polygon, push_pull};
use cc_m3d::vec::*;
use cc_m3d::wrap::{collect_points, place_wrapped};

fn boxed(m: &mut Model, lo: P3, hi: P3) -> f64 {
    m.change("box", |mm| {
        let d = mm.root_mut().unwrap();
        add_polygon(d, &[[lo[0], lo[1], lo[2]], [hi[0], lo[1], lo[2]], [hi[0], hi[1], lo[2]], [lo[0], hi[1], lo[2]]], None)?;
        let f = d.faces.keys().next().unwrap();
        push_pull(d, f, hi[2] - lo[2]);
        let sel: Vec<Sel> = d.faces.keys().map(|id| Sel::new("f", id)).collect();
        let iid = mm.make_group("root", &sel, "group", None)?.unwrap();
        Ok(iid)
    })
    .unwrap()
}

#[test]
fn wrap_collects_places_keeps_and_replaces() {
    let mut m = Model::new();
    let a = boxed(&mut m, [0.0, 0.0, 0.0], [2.0, 2.0, 2.0]);
    let b = boxed(&mut m, [3.0, 0.0, 0.0], [4.0, 1.0, 1.0]);
    let sel = [Sel::new("i", a), Sel::new("i", b)];
    let got = collect_points(&m, &[], &sel);
    assert_eq!((got.solids, got.curves, got.iids.len()), (2, 0, 2));
    assert_eq!(got.pts.len() / 3, 2 * 6 * 3 * 2, "two boxes: 36 corners of triangles");
    let hull = hull_tris(&got.pts, None);
    assert!(hull.ok, "hull of two boxes");
    let iid = m.change("wrap", |mm| place_wrapped(mm, &[], &hull.tris, false, &got.iids, &got.fids, &got.eids, "Wrap")).unwrap();
    assert_eq!(m.root().unwrap().insts.len(), 1, "the originals were replaced by the new group");
    let inst = m.root().unwrap().insts.get(iid).unwrap();
    let d = m.def(&inst.def).unwrap();
    assert_eq!(d.kind, "group");
    assert!(cc_m3d::solids::solid_info(d).closed, "a closed solid");
    assert_eq!(m.root().unwrap().insts.get(a), None);
    assert_eq!(m.root().unwrap().insts.get(b), None);
    m.undo().unwrap();
    assert_eq!(m.root().unwrap().insts.len(), 2, "undo brings the originals back");

    // keep the originals, box with margin
    let got = collect_points(&m, &[], &sel);
    let bb = box_tris(&got.pts, 0.5);
    assert!(bb.ok);
    let iid2 = m.change("wrap", |mm| place_wrapped(mm, &[], &bb.tris, true, &got.iids, &got.fids, &got.eids, "Wrap")).unwrap();
    assert_eq!(m.root().unwrap().insts.len(), 3, "kept the originals and added one");
    let d2 = m.def(&m.root().unwrap().insts.get(iid2).unwrap().def).unwrap();
    assert!(cc_m3d::solids::solid_info(d2).closed);
    let bb2 = m.def_bbox(&d2.id).unwrap();
    assert!((bb2.max[0] - bb2.min[0] - 5.0).abs() < 1e-6, "box around 0..4 plus 0.5 each side");

    // a selection of loose faces: collect and replace
    let mut m2 = Model::new();
    m2.change("f", |mm| {
        let d = mm.root_mut().unwrap();
        add_polygon(d, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]], None)?;
        let f = d.faces.keys().next().unwrap();
        push_pull(d, f, 1.0);
        Ok(())
    })
    .unwrap();
    let fids: Vec<f64> = m2.root().unwrap().faces.keys().collect();
    let sel: Vec<Sel> = fids.iter().map(|&id| Sel::new("f", id)).collect();
    let got = collect_points(&m2, &[], &sel);
    assert_eq!((got.solids, got.fids.len()), (6, 6));
    let hull = hull_tris(&got.pts, None);
    let _ = m2.change("wrap", |mm| place_wrapped(mm, &[], &hull.tris, false, &got.iids, &got.fids, &got.eids, "Wrap")).unwrap();
    assert_eq!(m2.root().unwrap().insts.len(), 1);
    assert!(m2.root().unwrap().faces.is_empty(), "the loose faces were replaced");
}
