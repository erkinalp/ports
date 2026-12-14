//! Ported from `modelcraft-v0.14.0/tests/bin/test-modelcraft-report.mjs` and `test-modelcraft-bclass.mjs` (the parts
//! that use model.js and the DOM-free modules).

mod common;

use cc_m3d::bclass::{CLASSES, STATUSES, clean_class, clean_status, counts_by_class, quantities_of, set_building_class};
use cc_m3d::ops::*;
use cc_m3d::report::*;
use cc_m3d::vec::*;
use cc_m3d::{Model, Sel};
use common::*;

/// A box lo..hi as a group (or component) at the root; optionally painted after the push/pull.
fn boxed(m: &mut Model, lo: P3, hi: P3, kind: &str, paint: Option<&str>) -> f64 {
    m.change("box", |mm| {
        let d = mm.root_mut().unwrap();
        add_polygon(d, &[[lo[0], lo[1], lo[2]], [hi[0], lo[1], lo[2]], [hi[0], hi[1], lo[2]], [lo[0], hi[1], lo[2]]], None)?;
        let f = d.faces.keys().next().unwrap();
        push_pull(d, f, hi[2] - lo[2]);
        if let Some(p) = paint {
            for f in d.faces.values_mut() {
                f.color = Some(p.to_string());
            }
        }
        let sel: Vec<Sel> = d.faces.keys().map(|id| Sel::new("f", id)).collect();
        mm.make_group("root", &sel, kind, None)
    })
    .unwrap()
    .unwrap()
}

fn label(c: Option<&str>, _s: Option<&str>) -> String {
    match c {
        None => "Default".into(),
        Some(x) if x.is_empty() => "Default".into(),
        Some(x) => x.to_string(),
    }
}

fn row<'a>(r: &'a Report, key: &str) -> &'a Row {
    r.rows.iter().find(|x| x.key == key).unwrap()
}

#[test]
fn report_figures_rows_totals_and_csv() {
    let mut m = Model::new();
    m.tags.push(cc_m3d::model::Tag { name: "Walls".into(), hidden: false });
    m.tags.push(cc_m3d::model::Tag { name: "Floors".into(), hidden: false });
    m.tags.push(cc_m3d::model::Tag { name: "Empty".into(), hidden: false });
    let a = boxed(&mut m, [0.0, 0.0, 0.0], [2.0, 3.0, 4.0], "component", Some("mat:brick"));
    let def_a = m.root().unwrap().insts.get(a).unwrap().def.clone();
    let b = boxed(&mut m, [10.0, 0.0, 0.0], [11.0, 1.0, 1.0], "group", Some("#ff0000"));
    let _ = m.change("tag", |mm| {
        mm.root_mut().unwrap().insts.get_mut(a).unwrap().tag = Some("Walls".into());
        mm.root_mut().unwrap().insts.get_mut(b).unwrap().tag = Some("Floors".into());
        Ok(())
    });
    let _ = m.change("copy", |mm| {
        let m = mmul(&translation([20.0, 0.0, 0.0]), &scaling(2.0, [0.0, 0.0, 0.0]));
        let c = cc_m3d::model::place(mm.root_mut().unwrap(), &def_a, &m);
        Ok(c)
    });
    assert_eq!(m.root().unwrap().insts.len(), 3, "three placements");

    let mut r = build_report(&m, &Opts::whole("tag"), &mut label);
    let walls = row(&r, "Walls");
    assert!(c6(walls.area, 52.0) && c6(walls.volume, 24.0) && walls.components == 1.0 && walls.groups == 0.0, "tag Walls");
    assert!(c6(row(&r, "Floors").area, 6.0) && c6(row(&r, "Floors").volume, 1.0) && row(&r, "Floors").groups == 1.0);
    assert!(c6(row(&r, "").area, 208.0) && c6(row(&r, "").volume, 192.0) && row(&r, "").components == 1.0);
    assert!(row(&r, "Empty").area == 0.0 && row(&r, "Empty").groups == 0.0);
    assert_eq!(r.rows.last().unwrap().key, "");
    assert_eq!(r.rows.first().unwrap().key, "Walls");
    assert!(c6(r.totals.area, 52.0 + 6.0 + 208.0) && c6(r.totals.volume, 24.0 + 1.0 + 192.0));
    assert_eq!((r.totals.solids, r.totals.open), (3.0, 0.0));

    r = build_report(&m, &Opts::whole("material"), &mut label);
    assert!(c6(row(&r, "mat:brick").area, 52.0 + 208.0) && c6(row(&r, "mat:brick").volume, 24.0 + 192.0));
    assert!(c6(row(&r, "#ff0000").area, 6.0) && c6(row(&r, "#ff0000").volume, 1.0));
    assert_eq!(r.rows.first().unwrap().key, "mat:brick", "biggest area first");

    r = build_report(&m, &Opts::whole("component"), &mut label);
    assert_eq!(r.rows.len(), 1);
    let cr = &r.rows[0];
    assert_eq!(cr.copies, 2.0);
    assert!(c6(cr.area_one, 52.0) && c6(cr.volume_one, 24.0) && c6(cr.area, 260.0) && c6(cr.volume, 216.0));

    // hidden things
    let _ = m.change("hide", |mm| {
        mm.root_mut().unwrap().insts.get_mut(b).unwrap().hidden = true;
        Ok(())
    });
    r = build_report(&m, &Opts::whole("tag"), &mut label);
    assert_eq!(row(&r, "Floors").groups, 0.0);
    assert!(c6(r.totals.area, 260.0));
    let mut o = Opts::whole("tag");
    o.hidden_count = true;
    r = build_report(&m, &o, &mut label);
    assert_eq!(row(&r, "Floors").groups, 1.0);
    assert!(c6(r.totals.area, 266.0));
    let _ = m.change("hide tag", |mm| {
        mm.root_mut().unwrap().insts.get_mut(b).unwrap().hidden = false;
        mm.set_tag_hidden("Walls", true);
        Ok(())
    });
    r = build_report(&m, &Opts::whole("tag"), &mut label);
    assert_eq!(row(&r, "Walls").components, 0.0);
    assert!(c6(r.totals.area, 214.0));
    let _ = m.change("show tag", |mm| {
        mm.set_tag_hidden("Walls", false);
        Ok(())
    });

    // the selection
    let sel = [Sel::new("i", b)];
    let o = Opts { by: "tag", hidden_count: false, sel: Some(&sel), path: &[] };
    r = build_report(&m, &o, &mut label);
    assert!(c6(r.totals.area, 6.0) && r.rows.len() == 1 && r.rows[0].key == "Floors");

    // inherited tag; refs
    let inner = boxed(&mut m, [30.0, 0.0, 0.0], [31.0, 1.0, 1.0], "group", None);
    let _ = m.change("untag", |mm| {
        mm.root_mut().unwrap().insts.get_mut(inner).unwrap().tag = None;
        Ok(())
    });
    let outer = m.change("outer", |mm| mm.make_group("root", &[Sel::new("i", inner)], "group", None)).unwrap().unwrap();
    let _ = m.change("tag outer", |mm| {
        mm.root_mut().unwrap().insts.get_mut(outer).unwrap().tag = Some("Floors".into());
        Ok(())
    });
    r = build_report(&m, &Opts::whole("tag"), &mut label);
    assert_eq!(row(&r, "Floors").groups, 3.0);
    assert!(c6(row(&r, "Floors").volume, 2.0));
    assert!(row(&r, "Floors").refs.len() == 2 && row(&r, "Floors").refs.iter().all(|x| x.t == "i"));

    // not closed / loose face / skew
    let mut m2 = Model::new();
    add_polygon(m2.root_mut().unwrap(), &[[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 3.0, 0.0], [0.0, 3.0, 0.0]], None).unwrap();
    let mut r2 = build_report(&m2, &Opts::whole("tag"), &mut label);
    assert!(c6(r2.totals.area, 6.0) && r2.totals.loose == 1.0 && r2.totals.open == 0.0 && r2.totals.solids == 0.0);
    let g = m2
        .change("g", |mm| {
            let sel: Vec<Sel> = mm.root().unwrap().faces.keys().map(|f| Sel::new("f", f)).collect();
            mm.make_group("root", &sel, "group", None)
        })
        .unwrap()
        .unwrap();
    r2 = build_report(&m2, &Opts::whole("tag"), &mut label);
    assert!(r2.totals.open == 1.0 && r2.totals.solids == 0.0 && r2.rows[0].open == 1.0 && c6(r2.rows[0].area, 6.0));
    let _ = m2.change("skew", |mm| {
        mm.root_mut().unwrap().insts.get_mut(g).unwrap().m =
            [1.0, 0.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        Ok(())
    });
    r2 = build_report(&m2, &Opts::whole("tag"), &mut label);
    assert!(c6(r2.totals.area, 18.0));

    let mut m3 = Model::new();
    let k = boxed(&mut m3, [0.0, 0.0, 0.0], [2.0, 3.0, 4.0], "group", None);
    let _ = m3.change("stretch", |mm| {
        mm.root_mut().unwrap().insts.get_mut(k).unwrap().m =
            [1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        Ok(())
    });
    let r3 = build_report(&m3, &Opts::whole("material"), &mut label);
    assert!(c6(r3.totals.area, 2.0 * (2.0 * 6.0 + 2.0 * 12.0 + 6.0 * 12.0)) && c6(r3.totals.volume, 144.0));
    assert_eq!((r3.rows.len(), r3.rows[0].key.as_str(), r3.rows[0].name.as_str()), (1, "", "Default"));

    // the CSV
    let tr = |k: &str| k.to_string();
    let area = |v: f64| format!("{v:.2}");
    let volume = |v: f64| format!("{v:.2}");
    let csv = report_csv(&build_report(&m, &Opts::whole("tag"), &mut label), &tr, &area, &volume, ',');
    let lines: Vec<&str> = csv.trim().split("\r\n").collect();
    assert_eq!(lines[0].split(',').count(), 6);
    assert!(lines[0].starts_with("mrep.col.tag,"));
    assert!(lines.last().unwrap().starts_with("mrep.total,"));
    let rep = Report {
        by: "tag".into(),
        rows: vec![Row { key: "=1".into(), name: "=cmd".into(), area: 1.0, ..Row::default() }],
        totals: Totals { area: 1.0, ..Totals::default() },
        cut: false,
    };
    assert!(report_csv(&rep, &tr, &|v| v.to_string(), &|v| v.to_string(), ',').contains("'=cmd"));
}

#[test]
fn building_class_words_fields_and_quantities() {
    assert_eq!(CLASSES.len(), 13);
    assert_eq!(STATUSES.join(","), "new,existing,demolish");
    assert_eq!(clean_class(Some("wall")), Some("wall"));
    assert_eq!(clean_class(Some("banana")), None);
    assert_eq!(clean_status(Some("existing")), Some("existing"));
    assert_eq!(clean_status(Some("Existing")), None);

    let mut m = Model::new();
    let wall = boxed(&mut m, [0.0, 0.0, 0.0], [4.0, 0.2, 3.0], "group", None);
    let door = boxed(&mut m, [20.0, 0.0, 0.0], [20.9, 0.1, 2.1], "group", None);
    let tilt = boxed(&mut m, [50.0, 0.0, 0.0], [54.0, 0.2, 3.0], "group", None);
    let _ = m.change("class", |mm| {
        let d = mm.root_mut().unwrap();
        set_building_class(d, &[wall], Some(Some("wall")), Some(Some("existing")));
        set_building_class(d, &[door], Some(Some("door")), Some(Some("demolish")));
        set_building_class(d, &[tilt], Some(Some("wall")), None);
        Ok(())
    });
    assert_eq!(m.root().unwrap().insts.get(wall).unwrap().ifc_class.as_deref(), Some("wall"));
    assert_eq!(m.root().unwrap().insts.get(wall).unwrap().ifc_status.as_deref(), Some("existing"));
    assert_eq!(counts_by_class(&m), vec![("wall".to_string(), 2.0), ("door".to_string(), 1.0)]);
    // untrusted file data is cleaned
    let j: serde_json::Value = serde_json::from_str(&m.to_json_string(false)).unwrap();
    let mut b = Model::new();
    ok(b.load(&j, false));
    assert_eq!(b.root().unwrap().insts.get(wall).unwrap().ifc_class.as_deref(), Some("wall"));
    assert!(m.to_json_string(false).contains("ifcClass"));
    // an unclassed model writes no key
    let mut plain = Model::new();
    assert!(!plain.to_json_string(false).contains("ifcClass"));

    // quantities: wall 4 x 0.2 x 3, door 0.9 x 0.1 x 2.1
    let idm = IDENT;
    let qw = quantities_of(&m, &m.root().unwrap().insts.get(wall).unwrap().def, &idm, "wall").unwrap();
    assert!(c6(qw.length.unwrap(), 4.0) && c6(qw.thickness.unwrap(), 0.2) && c6(qw.height.unwrap(), 3.0));
    assert!(c6(qw.volume.unwrap(), 2.4) && c6(qw.area, 26.8));
    let qd = quantities_of(&m, &m.root().unwrap().insts.get(door).unwrap().def, &idm, "door").unwrap();
    assert!(c6(qd.length.unwrap(), 0.9) && c6(qd.thickness.unwrap(), 0.1) && c6(qd.height.unwrap(), 2.1));

    // a tilted wall: volume and area only
    let tdef = m.root().unwrap().insts.get(tilt).unwrap().def.clone();
    let rot = rotation([1.0, 0.0, 0.0], 10.0_f64.to_radians(), [50.0, 0.0, 0.0]);
    let qt = quantities_of(&m, &tdef, &rot, "wall").unwrap();
    assert!(qt.length.is_none() && qt.height.is_none() && qt.thickness.is_none());
    assert!(c6(qt.volume.unwrap(), 4.0 * 0.2 * 3.0));

    // undo, copies
    let mut m7 = Model::new();
    let g7 = boxed(&mut m7, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], "group", None);
    let _ = m7.change("class", |mm| {
        set_building_class(mm.root_mut().unwrap(), &[g7], Some(Some("beam")), Some(Some("existing")));
        Ok(())
    });
    ok(m7.undo());
    let id0 = m7.root().unwrap().insts.keys().next().unwrap();
    assert!(m7.root().unwrap().insts.get(id0).unwrap().ifc_class.is_none());
    ok(m7.redo());
    let id0 = m7.root().unwrap().insts.keys().next().unwrap();
    assert_eq!(m7.root().unwrap().insts.get(id0).unwrap().ifc_class.as_deref(), Some("beam"));
    let _ = m7.change("copy", |mm| {
        let id = mm.root().unwrap().insts.keys().next().unwrap();
        copy_sel(mm.root_mut().unwrap(), &[Sel::new("i", id)]);
        Ok(())
    });
    assert!(
        m7.root().unwrap().insts.values().all(|i| i.ifc_class.as_deref() == Some("beam") && i.ifc_status.as_deref() == Some("existing"))
    );
    assert_eq!(set_building_class(m7.root_mut().unwrap(), &[999.0], Some(Some("wall")), None), 0);
    let _ = m7.change("clear", |mm| {
        let ids: Vec<f64> = mm.root().unwrap().insts.keys().collect();
        set_building_class(mm.root_mut().unwrap(), &ids, Some(None), Some(None));
        Ok(())
    });
    assert!(m7.root().unwrap().insts.values().all(|i| i.ifc_class.is_none() && i.ifc_status.is_none()));
}
