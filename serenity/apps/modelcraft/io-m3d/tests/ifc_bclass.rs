//! Ported from `modelcraft-v0.14.0/tests/bin/test-modelcraft-bclass.mjs`: the IFC writer turns a placement's building
//! class into the matching IFC4 element, writes its status in the common property set and its measured quantities in a
//! quantity set; an unclassed placement stays the generic element; a folder of classed groups exports its groups.

use cc_io_m3d::ifc;
use cc_m3d::Model;
use cc_m3d::bclass::set_building_class;
use cc_m3d::ops::{Sel, add_polygon, push_pull};
use cc_m3d::vec::*;

fn boxed(m: &mut Model, lo: P3, hi: P3, kind: &str, mtr: Option<M4>, name: &str) -> f64 {
    m.change("box", |mm| {
        let d = mm.root_mut().unwrap();
        add_polygon(d, &[[lo[0], lo[1], lo[2]], [hi[0], lo[1], lo[2]], [hi[0], hi[1], lo[2]], [lo[0], hi[1], lo[2]]], None)?;
        let f = d.faces.keys().next().unwrap();
        push_pull(d, f, hi[2] - lo[2]);
        let sel: Vec<Sel> = d.faces.keys().map(|id| Sel::new("f", id)).collect();
        let iid = mm.make_group("root", &sel, kind, None)?.unwrap();
        let inst = mm.root_mut().unwrap().insts.get_mut(iid).unwrap();
        if let Some(m) = mtr {
            inst.m = mmul(&m, &inst.m);
        }
        inst.name = Some(name.to_string());
        Ok(iid)
    })
    .unwrap()
}

#[test]
fn classed_elements_status_and_quantities() {
    let mut m = Model::new();
    let wall = boxed(
        &mut m,
        [0.0, 0.0, 0.0],
        [4.0, 0.2, 3.0],
        "group",
        Some(rotation([0.0, 0.0, 1.0], 37.0_f64.to_radians(), [0.0, 0.0, 0.0])),
        "North wall",
    );
    let slab = boxed(&mut m, [10.0, 0.0, 0.0], [14.0, 5.0, 0.25], "component", None, "Floor");
    let door = boxed(&mut m, [20.0, 0.0, 0.0], [20.9, 0.1, 2.1], "group", None, "Front door");
    let col = boxed(&mut m, [30.0, 0.0, 0.0], [30.3, 0.3, 3.0], "group", None, "Column");
    let plain = boxed(&mut m, [40.0, 0.0, 0.0], [41.0, 1.0, 1.0], "group", None, "Box");
    let _ = m.change("class", |mm| {
        let d = mm.root_mut().unwrap();
        set_building_class(d, &[wall], Some(Some("wall")), Some(Some("existing")));
        set_building_class(d, &[slab], Some(Some("slab")), Some(Some("new")));
        set_building_class(d, &[door], Some(Some("door")), Some(Some("demolish")));
        set_building_class(d, &[col], Some(Some("column")), None);
        let _ = plain;
        Ok(())
    });
    let ex = ifc::export_ifc_report(&m, "test", "2026-12-14T00:00:00.000Z");
    let r = &ex.report;
    assert_eq!((r.elements, r.plain), (4, 1));
    assert_eq!(r.by_class("wall"), 1);
    assert_eq!(r.by_class("slab"), 1);
    assert_eq!(r.by_class("door"), 1);
    assert!(r.quantities >= 12);
    let t = &ex.text;
    assert!(t.contains("IFCWALL(") && t.contains("IFCSLAB(") && t.contains("IFCDOOR(") && t.contains("IFCCOLUMN("));
    assert_eq!(t.matches("IFCBUILDINGELEMENTPROXY(").count(), 1, "Box stays generic");
    assert!(t.contains("Pset_WallCommon") && t.contains("'Status'") && t.contains("IFCLABEL('EXISTING')"));
    assert!(t.contains("Pset_DoorCommon") && t.contains("IFCLABEL('DEMOLISH')"));
    assert!(!t.contains("'Status'") || t.matches("'Status'").count() >= 3);
    assert!(t.contains("IFCELEMENTQUANTITY") && t.contains("'BaseQuantities'"));
    assert!(t.contains("IFCQUANTITYLENGTH('Length',$,$,4.,$)"));
    assert!(t.contains("IFCQUANTITYLENGTH('Thickness',$,$,0.2,$)"));
    assert!(t.contains("IFCQUANTITYLENGTH('Height',$,$,3.,$)"));
    assert!(t.contains("IFCQUANTITYVOLUME('NetVolume',$,$,2.4,$)"));
    assert!(t.contains("IFCQUANTITYAREA('GrossSurfaceArea',$,$,26.8,$)"));
    // the door's tail carries its overall height and width
    let dline = t.lines().find(|l| l.contains("IFCDOOR(")).unwrap();
    assert!(dline.contains("2.1,0.9,.NOTDEFINED.,.NOTDEFINED.,$"), "{dline}");

    // deterministic and unchanged for an unclassed model
    assert_eq!(ex.text, ifc::export_ifc_report(&m, "test", "2026-12-14T00:00:00.000Z").text);
    let p = Model::new();
    let e2 = ifc::export_ifc_report(&p, "x", "2026-12-14T00:00:00.000Z");
    assert_eq!((e2.report.elements, e2.report.plain), (0, 0));
    assert!(!e2.text.contains("IFCWALL"));
}

#[test]
fn folder_of_classed_groups_exports_its_groups() {
    let mut m = Model::new();
    let a = boxed(&mut m, [0.0, 0.0, 0.0], [3.0, 0.2, 2.5], "group", None, "Wall A");
    let b = boxed(&mut m, [0.0, 3.0, 0.0], [3.0, 3.2, 2.5], "group", None, "Wall B");
    let folder =
        m.change("folder", |mm| mm.make_group("root", &[Sel::new("i", a), Sel::new("i", b)], "group", Some("Building"))).unwrap().unwrap();
    let _ = m.change("class", |mm| {
        let fid = mm.root().unwrap().insts.get(folder).unwrap().def.clone();
        let fd = mm.defs.get_mut(&fid).unwrap();
        let ids: Vec<f64> = fd.insts.keys().collect();
        set_building_class(fd, &ids, Some(Some("wall")), Some(Some("new")));
        Ok(())
    });
    let ex = ifc::export_ifc_report(&m, "folder", "2026-12-14T00:00:00.000Z");
    assert_eq!(ex.text.matches("IFCWALL(").count(), 2);
    assert_eq!(ex.text.matches("IFCBUILDINGELEMENTPROXY(").count(), 0);
    assert_eq!(ex.report.by_class("wall"), 2);

    // without a class below, the folder is one generic element as before
    let mut m2 = Model::new();
    let a2 = boxed(&mut m2, [0.0, 0.0, 0.0], [3.0, 0.2, 2.5], "group", None, "Wall A");
    let _ = m2.change("folder", |mm| mm.make_group("root", &[Sel::new("i", a2)], "group", Some("Building")));
    let e2 = ifc::export_ifc_report(&m2, "x", "2026-12-14T00:00:00.000Z");
    assert_eq!(e2.text.matches("IFCBUILDINGELEMENTPROXY(").count(), 1);
}
